# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Numbers, frames, outlines and lines for the two Big Rig shells: the plain geometry under bigrig_kit.py.

Axes are those of toylib: +X right, +Y forward, +Z up, one unit is one centimetre.
"""

import math

from mathutils import Euler, Matrix, Vector

TAU = math.tau
UP = (0, 0, 1)


# ---------------------------------------------------------------------------------------------
# Numbers


def lerp(a, b, t):
    return a + (b - a) * t


def clamp(x, lo=0.0, hi=1.0):
    return max(lo, min(hi, x))


def smooth(t):
    """Smoothstep on 0..1."""
    t = clamp(t)
    return t * t * (3 - 2 * t)


def curve(points, x):
    """A smooth line through (x, value) points that never overshoots them (monotone cubic)."""
    pts = sorted(points)
    if x <= pts[0][0]:
        return pts[0][1]
    if x >= pts[-1][0]:
        return pts[-1][1]
    n = len(pts)
    slope = [(pts[i + 1][1] - pts[i][1]) / (pts[i + 1][0] - pts[i][0]) for i in range(n - 1)]
    tangent = [slope[0]] + [0.0] * (n - 2) + [slope[-1]]
    for i in range(1, n - 1):
        a, b = slope[i - 1], slope[i]
        if a * b > 0:
            wa = 2 * (pts[i + 1][0] - pts[i][0]) + (pts[i][0] - pts[i - 1][0])
            wb = (pts[i + 1][0] - pts[i][0]) + 2 * (pts[i][0] - pts[i - 1][0])
            tangent[i] = (wa + wb) / (wa / a + wb / b)
    i = next(k for k in range(n - 1) if pts[k][0] <= x <= pts[k + 1][0])
    h = pts[i + 1][0] - pts[i][0]
    t = (x - pts[i][0]) / h
    return (
        (2 * t**3 - 3 * t**2 + 1) * pts[i][1] + (t**3 - 2 * t**2 + t) * h * tangent[i]
        + (-2 * t**3 + 3 * t**2) * pts[i + 1][1] + (t**3 - t**2) * h * tangent[i + 1]
    )


def round_enough(sides, r):
    """Fewer sides for thin things: no flat may lie more than 0.025 mm inside the true circle."""
    return min(sides, max(5, math.ceil(math.pi / math.acos(max(1 - 0.0025 / max(r, 0.004), 0.0)))))


# ---------------------------------------------------------------------------------------------
# Placing things


def frame(at, z=UP, x=None):
    """Matrix with its origin at `at` and local Z along `z`. `x` is a hint for local X."""
    z = Vector(z).normalized()
    hint = Vector(x) if x is not None else Vector((1, 0, 0))
    if abs(hint.normalized().dot(z)) > 0.98:
        hint = Vector((0, 1, 0)) if abs(z.y) < 0.9 else Vector((0, 0, 1))
    y = z.cross(hint).normalized()
    m = Matrix((y.cross(z), y, z)).transposed().to_4x4()
    m.translation = Vector(at)
    return m


def wall(at, normal, up=UP):
    """Matrix for something that hangs on a wall: local Z along `normal`, local Y as far up as it can."""
    z = Vector(normal).normalized()
    x = Vector(up).cross(z)
    if x.length < 1e-4:
        x = Vector((1, 0, 0))
    x.normalize()
    m = Matrix((x, z.cross(x), z)).transposed().to_4x4()
    m.translation = Vector(at)
    return m


def turned(at, degrees):
    """Matrix from a position and Euler angles in degrees."""
    m = Euler([math.radians(a) for a in degrees]).to_matrix().to_4x4()
    m.translation = Vector(at)
    return m


# ---------------------------------------------------------------------------------------------
# Outlines and paths


def circle(r, n=24, at=(0, 0), start=0.0):
    return [(at[0] + r * math.cos(start + TAU * i / n), at[1] + r * math.sin(start + TAU * i / n)) for i in range(n)]


def fillet(points, radius, k=4, closed=True):
    """Rounds the corners of a 2D or 3D polyline with arcs. `radius` is one number or one per corner."""
    pts = [Vector(p) for p in points]
    n = len(pts)
    radii = list(radius) if isinstance(radius, (list, tuple)) else [radius] * n
    out = []
    for i, p in enumerate(pts):
        if not closed and i in (0, n - 1):
            out.append(p)
            continue
        u, v = pts[i - 1] - p, pts[(i + 1) % n] - p
        lu, lv = u.length, v.length
        if radii[i] <= 1e-5 or lu < 1e-6 or lv < 1e-6:
            out.append(p)
            continue
        u, v = u / lu, v / lv
        half = u.angle(v) / 2
        if half > math.pi / 2 - 1e-3:
            out.append(p)
            continue
        reach = min(radii[i] / math.tan(half), 0.49 * lu, 0.49 * lv)
        r = reach * math.tan(half)
        c = p + (u + v).normalized() * (r / math.sin(half))
        a, b = p + u * reach - c, p + v * reach - c
        turn = a.angle(b)
        for s in range(k + 1):
            t = s / k
            out.append(c + (a * math.sin((1 - t) * turn) + b * math.sin(t * turn)) / math.sin(turn))
    return [tuple(p) for p in out]


def rrect(w, h, r, k=3, at=(0, 0)):
    """Rounded rectangle, counter-clockwise, centred on `at`."""
    x, y = w / 2, h / 2
    r = min(r, x - 1e-4, y - 1e-4)
    pts = fillet([(x, -y), (x, y), (-x, y), (-x, -y)], r, k)
    return [(px + at[0], py + at[1]) for px, py in pts]


def shoulder(half, top, r, crown, k=7, n=7):
    """Half of an arched outline: from the side (x = `half`) round a corner of radius `r` and over a top that
    is `crown` higher in the middle, ending at (0, top). Side, corner and top meet without a kink."""
    fx = half - r
    for _ in range(5):
        phi = math.atan(2 * crown / max(fx, 1e-3))
        fx = half - r * (1 - math.sin(phi))
    cy = top - crown - r * math.cos(phi)
    pts = [(half - r + r * math.cos(a), cy + r * math.sin(a)) for a in [(math.pi / 2 - phi) * i / k for i in range(k + 1)]]
    pts += [(fx * (1 - i / n), top - crown * (1 - i / n) ** 2) for i in range(1, n + 1)]
    return pts


def inset(points, d):
    """Moves a closed 2D outline inwards by `d` (outwards if negative)."""
    n = len(points)
    area = sum(points[i][0] * points[(i + 1) % n][1] - points[(i + 1) % n][0] * points[i][1] for i in range(n))
    side = 1.0 if area > 0 else -1.0
    out = []
    for i in range(n):
        a, b, c = points[i - 1], points[i], points[(i + 1) % n]
        e0, e1 = Vector((b[0] - a[0], b[1] - a[1])), Vector((c[0] - b[0], c[1] - b[1]))
        if e0.length < 1e-7 or e1.length < 1e-7:
            out.append(b)
            continue
        e0.normalize()
        e1.normalize()
        n0, n1 = Vector((-e0.y, e0.x)) * side, Vector((-e1.y, e1.x)) * side
        m = n0 + n1
        m = m / max(m.dot(m) / 2, 0.35) if m.length > 1e-6 else n0
        out.append((b[0] + m.x * d, b[1] + m.y * d))
    return out


def resample(points, step, closed=False):
    """The same line with points about `step` apart. Corners sharper than 12 degrees stay."""
    pts = [Vector(p) for p in points]
    if closed:
        pts.append(pts[0])
    out = [pts[0]]
    for a, b in zip(pts, pts[1:]):
        count = max(1, round((b - a).length / step))
        out += [a.lerp(b, i / count) for i in range(1, count + 1)]
    if closed:
        out.pop()
    return out


def needed(lines, error, closed=False):
    """Which points of a line matter: the others lie closer than `error` to the straight way between their
    neighbours. `lines` are lines that belong together, point by point (the two edges of a strip)."""
    count = len(lines[0])

    def split(a, b):
        worst, where = error, None
        for line in lines:
            start, way = line[a], line[b % count] - line[a]
            size = max(way.length_squared, 1e-12)
            for i in range(a + 1, b):
                t = clamp((line[i] - start).dot(way) / size)
                off = (line[i] - start - way * t).length
                if off > worst:
                    worst, where = off, i
        return [] if where is None else split(a, where) + [where] + split(where, b)

    if closed:
        half = count // 2
        return [0] + split(0, half) + [half] + split(half, count)
    return [0] + split(0, count - 1) + [count - 1]


def evenly(points, step, closed=False, ends=True):
    """Positions spread evenly along a line: (index, share) pairs resolved to points. For rivets."""
    pts = [Vector(p) for p in points]
    if closed:
        pts.append(pts[0])
    lengths = [0.0]
    for a, b in zip(pts, pts[1:]):
        lengths.append(lengths[-1] + (b - a).length)
    total = lengths[-1]
    count = max(1, round(total / step))
    wanted = [total * i / count for i in range(count + (0 if closed or not ends else 1))]
    if not ends and not closed:
        wanted = [total * (i + 0.5) / count for i in range(count)]
    out, k = [], 0
    for d in wanted:
        while k < len(pts) - 2 and lengths[k + 1] < d:
            k += 1
        span = lengths[k + 1] - lengths[k]
        out.append((k, 0.0 if span < 1e-9 else (d - lengths[k]) / span))
    return out


def tangents(pts, closed=False):
    n = len(pts)
    out = []
    for i in range(n):
        a = pts[i - 1] if closed or i > 0 else pts[i]
        b = pts[(i + 1) % n] if closed or i < n - 1 else pts[i]
        d = b - a
        out.append(d.normalized() if d.length > 1e-9 else Vector((0, 1, 0)))
    return out


def transported(pts, closed=False):
    """Pairs of cross directions that turn as little as possible along a line."""
    ts = tangents(pts, closed)
    ref = Vector(UP) if abs(ts[0].z) < 0.9 else Vector((1, 0, 0))
    normal = (ref - ts[0] * ref.dot(ts[0])).normalized()
    out = []
    for i, t in enumerate(ts):
        if i:
            axis = ts[i - 1].cross(t)
            if axis.length > 1e-7:
                normal = Matrix.Rotation(ts[i - 1].angle(t), 3, axis.normalized()) @ normal
            normal = (normal - t * normal.dot(t)).normalized()
        out.append((normal, t.cross(normal)))
    if closed:
        # spread the twist left over at the seam
        t = ts[0]
        axis = ts[-1].cross(t)
        last = out[-1][0]
        if axis.length > 1e-7:
            last = Matrix.Rotation(ts[-1].angle(t), 3, axis.normalized()) @ last
        twist = math.atan2(last.cross(out[0][0]).dot(t), last.dot(out[0][0]))
        for i, (a, _) in enumerate(out):
            a = Matrix.Rotation(twist * i / len(out), 3, ts[i]) @ a
            out[i] = (a, ts[i].cross(a))
    return out
