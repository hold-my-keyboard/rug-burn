# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Outlines, paths and splines with exact normals. Angles are in degrees, lengths in centimetres.

An `Outline` is a flat curve whose points know which way is outside. Rounded corners are true arcs, so
everything made from an outline (plates, turned parts, swept bars) gets exact normals and clean highlights.
"""

import math
from contextlib import contextmanager

import numpy as np

TAU = math.tau


class Quality:
    """How finely round things are divided. A model script runs once per level of detail."""

    # How far a chord may lie from the true curve, per level, and the smallest thing worth keeping.
    ERROR = (0.0036, 0.016, 0.04, 0.11)
    SMALLEST = (0.0, 0.13, 0.36, 0.8)
    level = 0
    grain = 1.0

    @contextmanager
    def finer(self, factor):
        """Rounder shapes for the few things the eye rests on: lamps, gauges, the gun ring."""
        before, self.grain = self.grain, self.grain / factor
        try:
            yield
        finally:
            self.grain = before

    def arc(self, radius, degrees=90.0):
        """Segments for an arc. 0 means the rounding is too small to see at this level."""
        error = self.ERROR[self.level] * self.grain
        radius = abs(radius)
        if radius < error * 0.75:
            return 0
        half = math.acos(max(-1.0, 1.0 - error / max(radius, error)))
        return max(1, math.ceil(math.radians(abs(degrees)) / (2.0 * half) - 0.05))

    def sides(self, radius, least=None):
        """Sides of a full circle, always even."""
        least = (8, 6, 5, 4)[self.level] if least is None else least
        return max(least, 2 * math.ceil(max(1, self.arc(radius, 360.0)) / 2))

    def step(self, length):
        """Spacing of points on a gently curved surface."""
        return length * (1.0, 1.5, 2.2, 3.7)[self.level]

    def fine(self, level=0):
        """Whether details that belong to `level` and finer are wanted."""
        return self.level <= level


Q = Quality()


def lerp(a, b, t):
    return a + (b - a) * t


def smooth(t):
    """0 to 1 with soft ends."""
    t = min(1.0, max(0.0, t))
    return t * t * (3.0 - 2.0 * t)


def unit(a):
    a = np.asarray(a, float)
    length = np.linalg.norm(a, axis=-1, keepdims=True)
    return a / np.where(length < 1e-12, 1.0, length)


def area(p):
    """Signed area of a closed polygon, positive when it runs counter-clockwise."""
    x, y = p[:, 0], p[:, 1]
    return 0.5 * float(np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y))


class Outline:
    """A flat curve. `p` points, `m` outward unit normals, `o` the way each point moves when the outline grows.

    A sharp corner holds two entries at the same place with different normals. `bend` is the radius of the
    rounded corner a point belongs to (positive where the shape bulges, 0 elsewhere) and `tip` that corner
    before rounding, so that `inset` can shrink a shape by more than the radius of its corners.
    """

    def __init__(self, p, m, o=None, closed=True, bend=None, tip=None, spike=None):
        self.p, self.m = np.asarray(p, float), np.asarray(m, float)
        self.o = self.m.copy() if o is None else np.asarray(o, float)
        self.closed = closed
        self.bend = np.zeros(len(self.p)) if bend is None else np.asarray(bend, float)
        self.tip = self.p.copy() if tip is None else np.asarray(tip, float)
        self.spike = self.o.copy() if spike is None else np.asarray(spike, float)

    def _map(self, points, vectors, turn=False):
        pick = slice(None, None, -1) if turn else slice(None)
        return Outline(
            points(self.p)[pick], vectors(self.m)[pick], vectors(self.o)[pick], self.closed,
            self.bend[pick], points(self.tip)[pick], vectors(self.spike)[pick],
        )

    def moved(self, x=0.0, y=0.0):
        return self._map(lambda p: p + np.array([x, y]), lambda v: v)

    def turned(self, degrees):
        a = math.radians(degrees)
        r = np.array([[math.cos(a), math.sin(a)], [-math.sin(a), math.cos(a)]])
        return self._map(lambda p: p @ r, lambda v: v @ r)

    def mirrored(self):
        """Mirror image across the y axis."""
        s = np.array([-1.0, 1.0])
        return self._map(lambda p: p * s, lambda v: v * s, turn=True)

    def hole(self):
        """The same loop seen from the material around it."""
        out = self._map(lambda p: p, lambda v: -v, turn=True)
        out.bend = -out.bend
        return out

    def inset(self, d):
        """Points moved into the material by `d`."""
        out = self.p - self.o * d
        gone = (self.bend > 0) & (self.bend < d)
        out[gone] = (self.tip - self.spike * d)[gone]
        return out

    def grown(self, d):
        """The same shape, larger by `d` on every side (smaller when negative)."""
        return Outline(self.inset(-d) if d < 0 else self.p + self.o * d, self.m, self.o, self.closed)


def outline(corners, r=0.0, closed=True):
    """An outline through corners `(x, y)` or `(x, y, radius)`; `r` is the radius of corners without their own.

    Corners that turn by less than 28 degrees and have no radius count as points of a smooth curve.
    Closed outlines are turned counter-clockwise. Open ones keep their direction; outside is on the right.
    """
    p = np.array([c[:2] for c in corners], float)
    rad = np.array([c[2] if len(c) > 2 else r for c in corners], float)
    if closed and area(p) < 0:
        p, rad = p[::-1], rad[::-1]
    n = len(p)
    ahead = np.roll(p, -1, axis=0) - p
    if not closed:
        ahead[-1] = ahead[-2]
    length = np.linalg.norm(ahead, axis=1)
    e = unit(ahead)
    before = np.roll(e, 1, axis=0)
    if not closed:
        before[0] = e[0]
    turn = np.arctan2(before[:, 0] * e[:, 1] - before[:, 1] * e[:, 0], np.sum(before * e, axis=1))
    half = np.tan(np.abs(turn) / 2)
    reach = rad * half
    # Neighbouring corners share the edge between them.
    for i in range(n if closed else n - 1):
        j = (i + 1) % n
        need = reach[i] + reach[j]
        if need > length[i] * 0.999 and need > 0:
            f = length[i] * 0.999 / need
            reach[i] *= f
            reach[j] *= f
    ps, ms, os, bends, tips, spikes = [], [], [], [], [], []

    def add(at, normal, grow, bend=0.0, spike=None):
        ps.append(at), ms.append(normal), os.append(grow)
        bends.append(bend), tips.append(p[i]), spikes.append(grow if spike is None else spike)

    for i in range(n):
        m0 = np.array([before[i, 1], -before[i, 0]])
        m1 = np.array([e[i, 1], -e[i, 0]])
        a = abs(turn[i])
        miter = (m0 + m1) / max(1e-3, 1.0 + float(m0 @ m1))
        radius = reach[i] / half[i] if half[i] > 1e-6 else 0.0
        steps = Q.arc(radius, math.degrees(a)) if radius > 1e-6 and a > 1e-3 else 0
        if steps:
            left = turn[i] > 0
            centre = p[i] - before[i] * reach[i] + (-m0 if left else m0) * radius
            for k in range(steps + 1):
                t = turn[i] * k / steps
                c, s = math.cos(t), math.sin(t)
                m = np.array([m0[0] * c - m0[1] * s, m0[0] * s + m0[1] * c])
                add(centre + (m if left else -m) * radius, m, m, radius if left else -radius, miter)
        elif a < math.radians(28) and rad[i] == 0.0:
            add(p[i], unit(m0 + m1), miter)
        elif not closed and i in (0, n - 1):
            add(p[i], m0, m0)
        else:
            add(p[i], m0, miter)
            add(p[i], m1, miter)
    return Outline(ps, ms, os, closed, bends, tips, spikes)


def circle(r, x=0.0, y=0.0, sides=None):
    n = sides or Q.sides(r)
    a = TAU * (np.arange(n) + 0.5) / n
    m = np.stack([np.cos(a), np.sin(a)], 1)
    return Outline(m * r + np.array([x, y]), m)


def rrect(w, h, r, x=0.0, y=0.0):
    """Rounded rectangle centred on (x, y). `r` is one radius, or four from the lower left counter-clockwise."""
    rs = r if isinstance(r, (tuple, list)) else (r,) * 4
    a, b = w / 2, h / 2
    return outline([(x - a, y - b, rs[0]), (x + a, y - b, rs[1]), (x + a, y + b, rs[2]), (x - a, y + b, rs[3])])


def stadium(length, width, x=0.0, y=0.0):
    """A slot with round ends, along x."""
    return rrect(length, width, width / 2, x, y)


def arc(cx, cy, r, a0, a1, n=None):
    """Points of an arc from angle a0 to a1, both ends included."""
    n = n or max(2, Q.arc(r, a1 - a0))
    t = np.radians(np.linspace(a0, a1, n + 1))
    return [(cx + r * math.cos(a), cy + r * math.sin(a)) for a in t]


def sector(r0, r1, a0, a1, r=0.0):
    """A piece of a ring: curved slots and segments."""
    inner = arc(0, 0, r0, a1, a0)
    outer = arc(0, 0, r1, a0, a1)
    pts = [(*outer[0], r)] + outer[1:-1] + [(*outer[-1], r), (*inner[0], r)] + inner[1:-1] + [(*inner[-1], r)]
    return outline(pts)


def star(r_out, r_in, teeth, tip=0.3, root=0.3, r=0.0):
    """A toothed wheel. `tip` and `root` are the shares of a tooth pitch taken by the flat top and bottom."""
    pts = []
    step = TAU / teeth
    for i in range(teeth):
        a = i * step
        for radius, at in ((r_in, -root / 2), (r_in, root / 2), (r_out, 0.5 - tip / 2), (r_out, 0.5 + tip / 2)):
            pts.append((radius * math.cos(a + at * step), radius * math.sin(a + at * step), r))
    return outline(pts)


# ---------------------------------------------------------------------------------------------
# Paths in space


def path(points, r=0.0):
    """A polyline with rounded corners. Points are (x, y, z) or (x, y, z, radius)."""
    p = [np.array(c[:3], float) for c in points]
    rad = [c[3] if len(c) > 3 else r for c in points]
    out = [p[0]]
    for i in range(1, len(p) - 1):
        a, b = p[i - 1] - p[i], p[i + 1] - p[i]
        la, lb = np.linalg.norm(a), np.linalg.norm(b)
        ua, ub = a / la, b / lb
        inner = math.acos(max(-1.0, min(1.0, float(ua @ ub))))
        turn = math.pi - inner
        if rad[i] <= 0 or turn < 1e-3:
            out.append(p[i])
            continue
        reach = min(rad[i] * math.tan(turn / 2), la * 0.49, lb * 0.49)
        radius = reach / math.tan(turn / 2)
        centre = p[i] + unit(ua + ub) * (radius / math.cos(turn / 2))
        x = unit(p[i] + ua * reach - centre)
        y = unit(-ua - x * float(-ua @ x))
        for t in np.linspace(0, turn, max(2, Q.arc(radius + 0.1, math.degrees(turn)) + 1)):
            out.append(centre + (x * math.cos(t) + y * math.sin(t)) * radius)
    out.append(p[-1])
    return np.array(out)


def spline(points, step=0.12, closed=False):
    """A smooth curve through points (Catmull-Rom), with even spacing. Works in two and three dimensions."""
    p = np.array(points, float)
    step = Q.step(step)
    if closed:
        ext = np.vstack([p[-1:], p, p[:2]])
        spans = len(p)
    else:
        ext = np.vstack([2 * p[:1] - p[1:2], p, 2 * p[-1:] - p[-2:-1]])
        spans = len(p) - 1
    out = []
    for i in range(1, spans + 1):
        a, b, c, d = ext[i - 1], ext[i], ext[i + 1], ext[i + 2]
        n = max(2, math.ceil(np.linalg.norm(c - b) / step))
        for t in np.arange(n) / n:
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    if not closed:
        out.append(p[-1])
    return np.array(out)


def ribbon(points, widths, r=0.02):
    """A strip of the given width (one number or one per point) along a flat curve."""
    p = np.asarray(points, float)
    d = unit(np.gradient(p, axis=0))
    side = np.stack([-d[:, 1], d[:, 0]], 1) * (np.broadcast_to(widths, len(p))[:, None] / 2)
    right, left = p - side, (p + side)[::-1]
    corners = [tuple(k) for k in right] + [tuple(k) for k in left]
    for k in (0, len(p) - 1, len(p), -1):
        corners[k] = (*corners[k][:2], r)
    return outline(corners)


def curve_outline(points, step=0.12):
    """A closed smooth outline through points."""
    p = spline(points, step, closed=True)
    if area(p) < 0:
        p = p[::-1]
    t = unit(np.roll(p, -1, axis=0) - np.roll(p, 1, axis=0))
    return Outline(p, np.stack([t[:, 1], -t[:, 0]], 1))


def table(x, xs, ys):
    """Reads a value off a smooth curve through (xs, ys) without overshooting (monotone cubic)."""
    xs, ys = np.asarray(xs, float), np.asarray(ys, float)
    if xs[0] > xs[-1]:
        xs, ys = xs[::-1], ys[::-1]
    h = np.diff(xs)
    d = np.diff(ys, axis=0) / (h if ys.ndim == 1 else h[:, None])
    k = np.zeros_like(ys)
    for i in range(1, len(xs) - 1):
        a, b = d[i - 1], d[i]
        w1, w2 = 2 * h[i] + h[i - 1], h[i] + 2 * h[i - 1]
        with np.errstate(divide="ignore", invalid="ignore"):
            mean = (w1 + w2) / (w1 / a + w2 / b)
        k[i] = np.where(a * b > 0, mean, 0.0)
    k[0], k[-1] = d[0], d[-1]
    x = np.asarray(x, float)
    i = np.clip(np.searchsorted(xs, x) - 1, 0, len(xs) - 2)
    t = np.clip((x - xs[i]) / h[i], 0.0, 1.0)
    if ys.ndim > 1:
        t = t[..., None]
        hh = h[i][..., None]
    else:
        hh = h[i]
    a, b = ys[i], ys[i + 1]
    return (
        a * (2 * t**3 - 3 * t**2 + 1) + k[i] * hh * (t**3 - 2 * t**2 + t)
        + b * (3 * t**2 - 2 * t**3) + k[i + 1] * hh * (t**3 - t**2)
    )


def frames(p, up=None, closed=False):
    """Tangent, side and up vectors along a path that twist as little as possible."""
    p = np.asarray(p, float)
    if closed:
        t = unit(np.roll(p, -1, axis=0) - np.roll(p, 1, axis=0))
    else:
        d = unit(np.diff(p, axis=0))
        t = np.vstack([d[:1], unit(d[:-1] + d[1:]), d[-1:]])
    n = len(p)
    ups = np.zeros_like(p)
    first = np.array([0.0, 0.0, 1.0]) if up is None else np.asarray(up, float)
    if abs(float(unit(first) @ t[0])) > 0.95:
        first = np.array([1.0, 0.0, 0.0]) if abs(t[0][0]) < 0.9 else np.array([0.0, 1.0, 0.0])
    ups[0] = unit(first - t[0] * float(first @ t[0]))
    for i in range(1, n):
        v1 = p[i] - p[i - 1]
        c1 = max(float(v1 @ v1), 1e-12)
        r = ups[i - 1] - v1 * (2.0 / c1 * float(v1 @ ups[i - 1]))
        tl = t[i - 1] - v1 * (2.0 / c1 * float(v1 @ t[i - 1]))
        v2 = t[i] - tl
        c2 = float(v2 @ v2)
        if c2 > 1e-12:
            r = r - v2 * (2.0 / c2 * float(v2 @ r))
        ups[i] = unit(r - t[i] * float(r @ t[i]))
    if closed and n > 2:
        # Spread the leftover twist over the loop so that it closes.
        side = np.cross(t[0], ups[0])
        v1 = p[0] - p[-1]
        r = ups[-1] - v1 * (2.0 / float(v1 @ v1) * float(v1 @ ups[-1]))
        tl = t[-1] - v1 * (2.0 / float(v1 @ v1) * float(v1 @ t[-1]))
        v2 = t[0] - tl
        if float(v2 @ v2) > 1e-12:
            r = r - v2 * (2.0 / float(v2 @ v2) * float(v2 @ r))
        twist = math.atan2(float(r @ side), float(r @ ups[0]))
        for i in range(n):
            a = -twist * i / n
            s = np.cross(t[i], ups[i])
            ups[i] = ups[i] * math.cos(a) + s * math.sin(a)
    return t, np.cross(t, ups), ups


def pick(points, count, closed=False, bends=0.6):
    """`count` of many points along a line: closer together where it bends. `bends` is the share the bends get."""
    p = np.asarray(points, float)
    ring_ = np.vstack([p, p[:1]]) if closed else p
    d = np.diff(ring_, axis=0)
    length = np.linalg.norm(d, axis=1)
    t = d / np.maximum(length, 1e-9)[:, None]
    turn = np.arccos(np.clip(np.sum(t[1:] * t[:-1], axis=1), -1, 1))
    turn = np.concatenate([[0.0], turn]) if len(turn) else np.zeros(len(length))
    share = length / length.sum() * (1 - bends) + turn / max(turn.sum(), 1e-9) * bends
    s = np.concatenate([[0], np.cumsum(share)])
    want = np.linspace(0, s[-1], count + 1)[:-1] if closed else np.linspace(0, s[-1], count)
    return np.stack([np.interp(want, s, ring_[:, k]) for k in range(ring_.shape[1])], 1)
