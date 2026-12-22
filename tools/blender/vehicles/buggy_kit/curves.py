# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Curve maths for the two buggies: bent tubes, sweep frames, B-splines and flat shapes with holes.

Everything takes and returns numpy arrays, (n, 3) for paths and (n, 2) for flat outlines, so every
function can be tried without a scene.
"""

import functools
import math

import numpy as np

TAU = math.tau


def vec(*values):
    return np.array(values, dtype=float)


def unit(v):
    v = np.asarray(v, dtype=float)
    length = np.linalg.norm(v, axis=-1, keepdims=True)
    return v / np.maximum(length, 1e-12)


# ---------------------------------------------------------------------------------------------
# Paths


def bent(points, radius, step=math.radians(12)):
    """Rounds the corners of a polyline with arcs, like a tube bender does.

    `radius` is one bend radius or a list with one per point (the ends are ignored). A bend that does not
    fit between its neighbours gets a smaller radius.
    """
    pts = [np.asarray(p, dtype=float) for p in points]
    n = len(pts)
    radii = list(radius) if isinstance(radius, (list, tuple)) else [radius] * n
    out = [pts[0]]
    for i in range(1, n - 1):
        a, p, b = pts[i - 1], pts[i], pts[i + 1]
        la, lb = np.linalg.norm(a - p), np.linalg.norm(b - p)
        u, v = (a - p) / la, (b - p) / lb
        angle = math.acos(float(np.clip(u @ v, -1, 1)))  # between the two legs
        if angle > math.pi - 1e-3 or radii[i] <= 1e-6:
            out.append(p)
            continue
        # A leg between two bends is shared by them.
        room = min(la * (0.5 if i > 1 else 0.95), lb * (0.5 if i < n - 2 else 0.95))
        cut = min(radii[i] / math.tan(angle / 2), room)
        r = cut * math.tan(angle / 2)
        start, end = p + u * cut, p + v * cut
        centre = p + unit(u + v) * (r / math.sin(angle / 2))
        turn = math.pi - angle
        steps = max(1, math.ceil(turn / step))
        r0, r1 = start - centre, end - centre
        for k in range(steps + 1):
            f = k / steps
            out.append(centre + (r0 * math.sin((1 - f) * turn) + r1 * math.sin(f * turn)) / math.sin(turn))
    out.append(pts[-1])
    return np.array(out)


def smooth(points, per_segment=8, closed=False):
    """A smooth curve through all the points (centripetal Catmull-Rom)."""
    pts = [np.asarray(p, dtype=float) for p in points]
    if len(pts) < 3:
        return np.array(pts)
    ext = [pts[-1], *pts, pts[0], pts[1]] if closed else [2 * pts[0] - pts[1], *pts, 2 * pts[-1] - pts[-2]]
    out = []
    for p0, p1, p2, p3 in zip(ext, ext[1:], ext[2:], ext[3:]):
        t1 = max(np.linalg.norm(p1 - p0), 1e-6) ** 0.5
        t2 = t1 + max(np.linalg.norm(p2 - p1), 1e-6) ** 0.5
        t3 = t2 + max(np.linalg.norm(p3 - p2), 1e-6) ** 0.5
        for k in range(per_segment):
            t = t1 + (t2 - t1) * k / per_segment
            a1 = p0 * ((t1 - t) / t1) + p1 * (t / t1)
            a2 = p1 * ((t2 - t) / (t2 - t1)) + p2 * ((t - t1) / (t2 - t1))
            a3 = p2 * ((t3 - t) / (t3 - t2)) + p3 * ((t - t2) / (t3 - t2))
            b1 = a1 * ((t2 - t) / t2) + a2 * (t / t2)
            b2 = a2 * ((t3 - t) / (t3 - t1)) + a3 * ((t - t1) / (t3 - t1))
            out.append(b1 * ((t2 - t) / (t2 - t1)) + b2 * ((t - t1) / (t2 - t1)))
    if not closed:
        out.append(pts[-1])
    return np.array(out)


def frames(path, closed=False, up=None):
    """Tangent, normal and binormal at every point of a path, turning as little as possible."""
    path = np.asarray(path, dtype=float)
    if closed:
        tangents = unit(np.roll(path, -1, 0) - np.roll(path, 1, 0))
    else:
        tangents = unit(np.gradient(path, axis=0))
        tangents[0], tangents[-1] = unit(path[1] - path[0]), unit(path[-1] - path[-2])
    ref = np.asarray(up, dtype=float) if up is not None else vec(0, 0, 1)
    if abs(tangents[0] @ unit(ref)) > 0.95:
        ref = vec(1, 0, 0) if abs(tangents[0][0]) < 0.9 else vec(0, 1, 0)
    normal = unit(ref - tangents[0] * (ref @ tangents[0]))
    normals = [normal]
    for a, b in zip(tangents, tangents[1:]):
        # Reflect twice, which carries the frame along without twist.
        axis = np.cross(a, b)
        s = np.linalg.norm(axis)
        if s > 1e-9:
            axis /= s
            c = float(np.clip(a @ b, -1, 1))
            normal = normal * c + np.cross(axis, normal) * s + axis * (axis @ normal) * (1 - c)
        normal = unit(normal - b * (normal @ b))
        normals.append(normal)
    normals = np.array(normals)
    return tangents, normals, np.cross(tangents, normals)


def lengths(path):
    """Distance travelled at every point of a path."""
    return np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])


def helix(a, b, radius, turns, per_turn, flat_ends=0.75):
    """A coil from a to b. The first and last `flat_ends` turns lie close together like on a real spring."""
    a, b = np.asarray(a, dtype=float), np.asarray(b, dtype=float)
    steps = max(4, int(turns * per_turn))
    k = np.arange(steps + 1) / steps
    edge = min(flat_ends / turns, 0.3)
    pitch = np.clip(0.3 + 0.7 * np.minimum(k, 1 - k) / edge, 0, 1)
    rise = np.concatenate([[0], np.cumsum((pitch[1:] + pitch[:-1]) / 2)])
    rise /= rise[-1]
    axis = b - a
    z = unit(axis)
    x = unit(np.cross(vec(1, 0, 0) if abs(z[0]) < 0.9 else vec(0, 1, 0), z))
    y = np.cross(z, x)
    angle = (TAU * turns * k)[:, None]
    return a + axis * rise[:, None] + radius * (np.cos(angle) * x + np.sin(angle) * y)


# ---------------------------------------------------------------------------------------------
# B-splines: the surfaces of all moulded panels


@functools.lru_cache(maxsize=64)
def spline_basis(count, samples_per_span, closed=False):
    """Matrices (positions, first derivatives) that turn `count` control points into points on a smooth cubic
    B-spline. Open splines start and end exactly at the first and last control point."""
    spans = count if closed else count - 3
    n = max(1, samples_per_span) * spans
    ts = np.arange(n) / samples_per_span if closed else np.arange(n + 1) / samples_per_span
    if closed:
        value, slope = np.zeros((len(ts), count)), np.zeros((len(ts), count))
        for row, t in enumerate(ts):
            i = int(t)
            f = t - i
            weights = ((1 - f) ** 3 / 6, (3 * f**3 - 6 * f**2 + 4) / 6, (-3 * f**3 + 3 * f**2 + 3 * f + 1) / 6, f**3 / 6)
            slopes = (-((1 - f) ** 2) / 2, (9 * f**2 - 12 * f) / 6, (-9 * f**2 + 6 * f + 3) / 6, f**2 / 2)
            for k in range(4):
                value[row, (i + k) % count] += weights[k]
                slope[row, (i + k) % count] += slopes[k]
        return value, slope
    knots = np.concatenate([[0] * 3, np.arange(spans + 1), [spans] * 3]).astype(float)

    def basis(degree, t):
        span = min(int(t), spans - 1) + 3
        out = np.zeros(len(knots) - 1)
        out[span] = 1.0
        for d in range(1, degree + 1):
            for i in range(len(knots) - 1 - d):
                left, right = knots[i + d] - knots[i], knots[i + d + 1] - knots[i + 1]
                a = (t - knots[i]) / left * out[i] if left > 0 else 0.0
                b = (knots[i + d + 1] - t) / right * out[i + 1] if right > 0 else 0.0
                out[i] = a + b
        return out

    value, slope = np.zeros((len(ts), count)), np.zeros((len(ts), count))
    for row, t in enumerate(ts):
        value[row] = basis(3, t)[:count]
        lower = basis(2, t)
        for i in range(count):
            left, right = knots[i + 3] - knots[i], knots[i + 4] - knots[i + 1]
            slope[row, i] = 3 * ((lower[i] / left if left > 0 else 0) - (lower[i + 1] / right if right > 0 else 0))
    return value, slope


def spline(points, samples_per_span=6, closed=False):
    """Points on the B-spline of a control polygon."""
    pts = np.asarray(points, dtype=float)
    value, _ = spline_basis(len(pts), samples_per_span, closed)
    return value @ pts


def track(pairs):
    """A smooth function through (x, y) pairs that never overshoots. For widths and heights along the car."""
    xs, ys = np.array(sorted(pairs), dtype=float).T
    h, d = np.diff(xs), np.diff(ys) / np.diff(xs)
    m = np.zeros(len(xs))
    m[0], m[-1] = d[0], d[-1]
    for i in range(1, len(xs) - 1):
        if d[i - 1] * d[i] > 0:
            w1, w2 = 2 * h[i] + h[i - 1], h[i] + 2 * h[i - 1]
            m[i] = (w1 + w2) / (w1 / d[i - 1] + w2 / d[i])

    def f(x):
        x = np.clip(x, xs[0], xs[-1])
        i = np.clip(np.searchsorted(xs, x, side="right") - 1, 0, len(xs) - 2)
        t = (x - xs[i]) / h[i]
        return (
            (2 * t**3 - 3 * t**2 + 1) * ys[i] + (t**3 - 2 * t**2 + t) * h[i] * m[i]
            + (-2 * t**3 + 3 * t**2) * ys[i + 1] + (t**3 - t**2) * h[i] * m[i + 1]
        )

    return f


# ---------------------------------------------------------------------------------------------
# Flat outlines


def area(loop):
    x, y = np.asarray(loop, dtype=float).T
    return float(np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y)) / 2


def rounded(points, radius, step=math.radians(18)):
    """A closed flat outline with round corners. `radius` is one number or one per corner."""
    pts = [np.asarray(p, dtype=float) for p in points]
    n = len(pts)
    radii = list(radius) if isinstance(radius, (list, tuple)) else [radius] * n
    out = []
    for i in range(n):
        a, p, b = pts[i - 1], pts[i], pts[(i + 1) % n]
        la, lb = np.linalg.norm(a - p), np.linalg.norm(b - p)
        u, v = (a - p) / la, (b - p) / lb
        angle = math.acos(float(np.clip(u @ v, -1, 1)))
        if radii[i] <= 1e-6 or angle > math.pi - 1e-2:
            out.append(p)
            continue
        cut = min(radii[i] / math.tan(angle / 2), la * 0.49, lb * 0.49)
        r = cut * math.tan(angle / 2)
        centre = p + unit(u + v) * (r / math.sin(angle / 2))
        turn = math.pi - angle
        steps = max(1, math.ceil(turn / step))
        r0, r1 = p + u * cut - centre, p + v * cut - centre
        for k in range(steps + 1):
            f = k / steps
            out.append(centre + (r0 * math.sin((1 - f) * turn) + r1 * math.sin(f * turn)) / math.sin(turn))
    return np.array(out)


def rect(w, h, r=0.0, at=(0.0, 0.0), step=math.radians(18)):
    """A rectangle with round corners as an outline."""
    x, y = at
    corners = [(x - w / 2, y - h / 2), (x + w / 2, y - h / 2), (x + w / 2, y + h / 2), (x - w / 2, y + h / 2)]
    return rounded(corners, min(r, w * 0.499, h * 0.499), step) if r else np.array(corners, dtype=float)


def circle(r, n=24, at=(0.0, 0.0), phase=0.0):
    angle = TAU * np.arange(n) / n + phase
    return np.stack([at[0] + r * np.cos(angle), at[1] + r * np.sin(angle)], 1)


def inset(loop, distance):
    """Moves a closed counter-clockwise outline inwards (or a clockwise hole outwards from its opening)."""
    loop = np.asarray(loop, dtype=float)
    before, after = unit(loop - np.roll(loop, 1, 0)), unit(np.roll(loop, -1, 0) - loop)
    n0, n1 = np.stack([-before[:, 1], before[:, 0]], 1), np.stack([-after[:, 1], after[:, 0]], 1)
    mid = unit(n0 + n1)
    stretch = 1.0 / np.clip(np.sum(mid * n0, axis=1), 0.5, 1.0)
    return loop + mid * (distance * stretch)[:, None]


# ---------------------------------------------------------------------------------------------
# Signed distances: negative inside. They cut windows, arches and holes into panels.


def disc(cx, cy, r):
    return lambda x, y: np.hypot(x - cx, y - cy) - r


def shape(points, radius=0.0):
    """The signed distance to a flat outline whose outer corners are rounded by `radius`."""
    pts = np.asarray(points, dtype=float)
    if area(pts) < 0:
        pts = pts[::-1]
    core = inset(pts, radius) if radius else pts
    nxt = np.roll(core, -1, 0)

    def f(x, y):
        p = np.stack([np.asarray(x, dtype=float), np.asarray(y, dtype=float)], -1)[..., None, :]
        edge = nxt - core
        w = p - core
        t = np.clip(np.sum(w * edge, -1) / np.maximum(np.sum(edge * edge, -1), 1e-12), 0, 1)
        d = np.min(np.linalg.norm(w - edge * t[..., None], axis=-1), -1)
        # Crossing test for the sign.
        up = (core[:, 1] <= p[..., 1]) & (nxt[:, 1] > p[..., 1])
        down = (core[:, 1] > p[..., 1]) & (nxt[:, 1] <= p[..., 1])
        side = edge[:, 0] * w[..., 1] - edge[:, 1] * w[..., 0]
        wind = np.sum(up & (side > 0), -1) - np.sum(down & (side < 0), -1)
        return np.where(wind != 0, -d, d) - radius

    return f


def union(*fs):
    return lambda x, y: np.min([f(x, y) for f in fs], axis=0)


def needed(path, tolerance, reach=math.inf, closed=True):
    """Indices of the points a line needs to stay within `tolerance`, with no gap longer than `reach`."""
    path = np.asarray(path, dtype=float)
    count = len(path)
    if closed:
        far = int(np.argmax(np.linalg.norm(path - path[0], axis=1)))
        keep, stack = {0, far}, [(0, far), (far, count)]
        line = np.concatenate([path, path[:1]])
    else:
        keep, stack, line = {0, count - 1}, [(0, count - 1)], path
    while stack:
        a, b = stack.pop()
        if b - a < 2:
            continue
        chord = line[b] - line[a]
        size = float(chord @ chord)
        part = line[a + 1 : b] - line[a]
        t = np.clip(part @ chord / size, 0, 1) if size > 1e-12 else np.zeros(len(part))
        off = np.linalg.norm(part - t[:, None] * chord, axis=1)
        worst = int(np.argmax(off))
        if off[worst] > tolerance:
            split = a + 1 + worst
        elif size > reach * reach:
            split = (a + b) // 2
        else:
            continue
        keep.add(split)
        stack += [(a, split), (split, b)]
    return sorted(keep)


def thinned(path, tolerance, closed=True, least=3):
    """The line with only the points it needs, or unchanged if fewer than `least` would be left."""
    path = np.asarray(path, dtype=float)
    kept = needed(path, tolerance, closed=closed)
    return path[kept] if len(kept) >= least else path
