# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Smooth painted bodies for the two Die-Cast Muscle shells (brickhouse.py and nightshift.py).

A body is a formula first and a mesh second:

  * A `Block` is a rounded solid between six smooth sheets: sides, top, bottom, nose and tail. `Weld` melts
    the cabin onto the lower body with a fillet.
  * `skin()` lays one grid of quads over both, with rows packed where the surface bends, and pulls every
    vertex onto the formula.
  * Windows, arches and panel gaps are cut out of the finished mesh. The shading normals of painted faces
    always come from the formula, never from the triangles, so reflections stay calm right up to a cut.

Lines are softened polylines: straight and taut between their corners, never wavy.
Blender axes: +Y forward, +Z up, +X right. Units are centimetres.
"""

import numpy as np

# ---------------------------------------------------------------------------------------------
# Lines


def ramp(t, soft):
    """max(0, t) with a rounded corner about `soft` wide on both sides."""
    s = soft / 3.0
    return s * np.logaddexp(0.0, np.asarray(t, float) / s)


def step(t, soft):
    """0 to 1 across t = 0, about `soft` wide on both sides."""
    return 0.5 * (1.0 + np.tanh(1.5 * np.asarray(t, float) / soft))


class Line:
    """value(t) through a polyline whose corners are rounded. `soft` is one number or one per inner
    corner: how far the bend reaches to both sides."""

    def __init__(self, points, soft=0.5):
        p = np.asarray(points, float)
        slopes = np.diff(p[:, 1]) / np.diff(p[:, 0])
        self.start, self.slope = p[0], slopes[0]
        softs = soft if isinstance(soft, (list, tuple)) else [soft] * (len(p) - 2)
        self.bends = list(zip(p[1:-1, 0], np.diff(slopes), softs))

    def __call__(self, t):
        t = np.asarray(t, float)
        out = self.start[1] + self.slope * (t - self.start[0])
        for at, bend, soft in self.bends:
            out = out + bend * ramp(t - at, soft)
        return out


# ---------------------------------------------------------------------------------------------
# Formulas


class Field:
    """A solid given by a function that is negative inside. Points are arrays of shape (n, 3)."""

    H = 1e-4

    def value(self, p):
        raise NotImplementedError

    def rough(self, p):
        """A cheaper function with nearly the same sign."""
        return self.value(p)

    def gradient(self, p):
        out = np.empty_like(p)
        for axis in range(3):
            d = np.zeros(3)
            d[axis] = self.H
            out[:, axis] = self.value(p + d) - self.value(p - d)
        return out / (2 * self.H)

    def distance(self, p):
        """Signed distance, exact to first order near the surface."""
        return self.value(p) / np.maximum(np.linalg.norm(self.gradient(p), axis=1), 1e-6)

    def normal(self, p):
        g = self.gradient(np.asarray(p, float).reshape(-1, 3))
        return g / np.maximum(np.linalg.norm(g, axis=1), 1e-12)[:, None]

    def project(self, p, steps=14, reach=0.06):
        """Moves points onto the surface."""
        p = np.array(p, float)
        for _ in range(steps):
            g = self.gradient(p)
            move = g * (self.value(p) / np.maximum((g * g).sum(1), 1e-9))[:, None]
            length = np.linalg.norm(move, axis=1)
            p -= move * np.minimum(1.0, reach / np.maximum(length, 1e-12))[:, None]
        return p

    def hit(self, start, direction, length, coarse=120):
        """Where rays from outside meet the surface. `direction` is one unit vector, or one per ray.
        Raises if a ray misses."""
        start = np.asarray(start, float).reshape(-1, 3)
        d = np.broadcast_to(np.asarray(direction, float), start.shape)
        ts = np.linspace(0.0, length, coarse)
        inside = np.stack([self.rough(start + d * t) < 0 for t in ts])
        first = np.argmax(inside, axis=0)
        lost = ~inside.any(axis=0) | (first == 0)
        if lost.any():
            raise ValueError(f"{lost.sum()} of {len(start)} rays miss the body, first from {start[lost][0].round(3)}")
        lo, hi = ts[first - 1], ts[first]
        for _ in range(22):
            mid = (lo + hi) / 2
            deep = self.rough(start + d * mid[:, None]) < 0
            lo, hi = np.where(deep, lo, mid), np.where(deep, mid, hi)
        t = (lo + hi) / 2
        for _ in range(6):
            p = start + d * t[:, None]
            slope = (self.gradient(p) * d).sum(1)
            slope = np.where(np.abs(slope) < 1e-3, -1e-3, slope)
            t = t - np.clip(self.value(p) / slope, -0.03, 0.03)
        return start + d * t[:, None]

    def around(self, centre, angles, reach=6.0):
        """Points of the horizontal outline at the height of `centre`, seen from `centre` under the given
        angles (radians, 0 = forward, positive = right)."""
        a = np.asarray(angles, float)
        out = np.stack([np.sin(a), np.cos(a), np.zeros_like(a)], axis=1)
        return self.hit(np.asarray(centre, float) + out * reach, -out, reach)


def _radius(r):
    return r if callable(r) else (lambda x, y, z: r)


class Block(Field):
    """The rounded solid between six sheets.

    side(y, z) -> half width, top(x, y) and bottom(x, y) -> height, nose(x, z) and tail(x, z) -> y. All get
    |x|. Every sheet has a radius (number or function of x, y, z): how far from its edges it starts to
    bend. `power` above 2 lets the bend start gently, which is what makes painted edges look taut."""

    def __init__(self, side, top, bottom, nose, tail, radii, power=2.3):
        self.side, self.top, self.bottom, self.nose, self.tail = side, top, bottom, nose, tail
        self.radii = {k: _radius(v) for k, v in radii.items()}
        self.power = power

    def value(self, p):
        x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        r = self.radii
        total = 0.0
        for gap, radius in (
            (x - self.side(y, z), r["side"]),
            (z - self.top(x, y), r["top"]),
            (self.bottom(x, y) - z, r["bottom"]),
            (y - self.nose(x, z), r["nose"]),
            (self.tail(x, z) - y, r["tail"]),
        ):
            total = total + np.maximum(0.0, 1.0 + gap / radius(x, y, z)) ** self.power
        return np.maximum(total, 1e-12) ** (1.0 / self.power) - 1.0


class Weld(Field):
    """Two solids melted together. The inner corner between them gets a fillet of `radius`."""

    def __init__(self, a, b, radius):
        self.a, self.b, self.radius = a, b, _radius(radius)

    def rough(self, p):
        return np.minimum(self.a.value(p), self.b.value(p))

    def value(self, p):
        da, db = self.a.distance(p), self.b.distance(p)
        r = self.radius(np.abs(p[:, 0]), p[:, 1], p[:, 2])
        u, v = np.maximum(r - da, 0.0), np.maximum(r - db, 0.0)
        return np.maximum(r, np.minimum(da, db)) - np.sqrt(u * u + v * v)


# ---------------------------------------------------------------------------------------------
# The grid


def rows(length, step_size, start=(), end=()):
    """Fractions from 0 to 1 along `length`: at the given distances from both ends, even steps between."""
    head = [0.0, *start]
    tail = sorted(length - d for d in (0.0, *end))
    gap = tail[0] - head[-1]
    n = max(1, round(gap / step_size))
    middle = [head[-1] + gap * k / n for k in range(1, n)]
    return np.array(head + middle + tail) / length


def _settle(fx, fy, fz, x, y, z, steps=40):
    """Solves x = fx(y, z), y = fy(x, z), z = fz(x, y) by going round."""
    for _ in range(steps):
        x = fx(y, z)
        y = 0.4 * y + 0.6 * fy(x, z)
        z = 0.4 * z + 0.6 * fz(x, y)
    return np.stack(np.broadcast_arrays(x, y, z), axis=-1)


def _lerp(a, b, t):
    return a + (b - a) * t


class Rows:
    """Where the grid lines run, as fractions (see `rows`).

    cabin_x: middle of the roof to its edge. wing_x: cabin edge to shoulder. nose_y: windshield to nose.
    cabin_y: rear window to windshield. tail_y: tail to rear window. side_z: bottom to shoulder.
    cabin_z: shoulder level to roof edge."""

    def __init__(self, cabin_x, wing_x, nose_y, cabin_y, tail_y, side_z, cabin_z):
        self.cabin_x, self.wing_x = cabin_x, wing_x
        self.nose_y, self.cabin_y, self.tail_y = nose_y, cabin_y, tail_y
        self.side_z, self.cabin_z = side_z, cabin_z


def skin(body, cabin, weld, r):
    """The closed skin of a lower body with a cabin on top. Returns (points, quads), quads facing out."""
    # The two corners of the cabin at the level of the body.
    guess = (np.array([1.0]), np.array([0.0]), np.array([1.4]))
    front = _settle(cabin.side, cabin.nose, body.top, *guess)[0]
    rear = _settle(cabin.side, cabin.tail, body.top, *guess)[0]

    def edge_x(y, z):
        return cabin.side(np.clip(y, rear[1], front[1]), z)

    def solve(fx, fy, fz, shape, at=(0.8, 0.0, 1.3)):
        return _settle(fx, fy, fz, *(np.full(shape, v) for v in at))

    patches = []

    def add(points, flip=False):
        patches.append((points, flip))
        return points

    ax, wx = r.cabin_x[:, None], r.wing_x[:, None]
    ny, cy, ty = r.nose_y[None, :], r.cabin_y[None, :], r.tail_y[None, :]
    nx, nw = len(r.cabin_x), len(r.wing_x)

    # Cabin: sides first, because their foot decides where the cross lines of the body run.
    cz = r.cabin_z[:, None]
    wall = add(solve(
        cabin.side,
        lambda x, z: _lerp(cabin.tail(x, z), cabin.nose(x, z), cy),
        lambda x, y: _lerp(body.top(x, y), cabin.top(x, y), cz),
        (len(r.cabin_z), len(r.cabin_y)),
    ))
    foot_y = wall[0, :, 1][None, :]
    add(solve(
        lambda y, z: ax * edge_x(y, z),
        lambda x, z: _lerp(cabin.tail(x, z), cabin.nose(x, z), cy),
        cabin.top, (nx, len(r.cabin_y)),
    ))
    gz = r.cabin_z[None, :]
    feet = []
    for sheet in (cabin.nose, cabin.tail):
        window = add(solve(
            lambda y, z: ax * edge_x(y, z), sheet,
            lambda x, y: _lerp(body.top(x, y), cabin.top(x, y), gz),
            (nx, len(r.cabin_z)),
        ))
        feet.append(window[:, 0, 1][:, None])

    # Hood and deck, inside the width of the cabin.
    hood = add(solve(
        lambda y, z: ax * edge_x(y, z),
        lambda x, z: _lerp(feet[0], body.nose(x, z), ny),
        body.top, (nx, len(r.nose_y)), (0.8, 2.0, 1.3),
    ))
    deck = add(solve(
        lambda y, z: ax * edge_x(y, z),
        lambda x, z: _lerp(body.tail(x, z), feet[1], ty),
        body.top, (nx, len(r.tail_y)), (0.8, -2.6, 1.3),
    ))

    # The strip between cabin and shoulder, and the flank below it, run over the whole length.
    parts = (
        (ty, lambda x, z: _lerp(body.tail(x, z), rear[1], ty), -2.6),
        (cy, lambda x, z: np.broadcast_to(foot_y, x.shape), 0.0),
        (ny, lambda x, z: _lerp(front[1], body.nose(x, z), ny), 2.0),
    )
    sz = r.side_z[:, None]
    wings, flanks = [], []
    for t, fy, y0 in parts:
        wings.append(add(solve(
            lambda y, z: _lerp(edge_x(y, z), body.side(y, z), wx), fy, body.top, (nw, t.size), (1.3, y0, 1.3),
        )))
        flanks.append(add(solve(
            body.side, fy, lambda x, y: _lerp(body.bottom(x, y), body.top(x, y), sz),
            (len(r.side_z), t.size), (1.4, y0, 1.0),
        )))

    # Nose, tail and floor continue the lines that arrive at their edges.
    def ratio(row):
        return row[:, 0] / body.side(row[:, 1], row[:, 2])

    nose_x = np.concatenate([ratio(hood[:, -1]), ratio(wings[2][1:, -1])])
    tail_x = np.concatenate([ratio(deck[:, 0]), ratio(wings[0][1:, 0])])
    fz = r.side_z[None, :]
    for sheet, f, y0 in ((body.nose, nose_x, 3.4), (body.tail, tail_x, -3.4)):
        add(solve(
            lambda y, z: f[:, None] * body.side(y, z), sheet,
            lambda x, y: _lerp(body.bottom(x, y), body.top(x, y), fz),
            (len(f), len(r.side_z)), (0.8, y0, 1.0),
        ))
    sill = np.concatenate([flanks[0][0], flanks[1][0, 1:], flanks[2][0, 1:]])
    s = ((sill[:, 1] - sill[0, 1]) / (sill[-1, 1] - sill[0, 1]))[None, :]
    across = _lerp(tail_x[:, None], nose_x[:, None], s)
    ends = body.tail(sill[:, 0], sill[:, 2])[None, :], body.nose(sill[:, 0], sill[:, 2])[None, :]
    add(solve(
        lambda y, z: across * body.side(y, z),
        lambda x, z: sill[:, 1][None, :] + _lerp(body.tail(x, z) - ends[0], body.nose(x, z) - ends[1], s),
        body.bottom, across.shape, (0.8, 0.0, 0.5),
    ))
    return _stitch(patches, weld)


def box_skin(block, a, b, c):
    """The closed skin of a single block. Rows as fractions: `a` from the middle to the side, `b` from tail to
    nose, `c` from bottom to top."""
    ax, by, cz = a[:, None], b[None, :], c[:, None]
    ac, cn = a[:, None], c[None, :]
    patches = []

    def solve(fx, fy, fz, shape):
        patches.append((_settle(fx, fy, fz, *(np.full(shape, v) for v in (0.1, 0.0, 1.0)), steps=60), False))

    def along(x, z):
        return _lerp(block.tail(x, z), block.nose(x, z), by)

    for sheet in (block.top, block.bottom):
        solve(lambda y, z: ax * block.side(y, z), along, sheet, (len(a), len(b)))
    solve(block.side, along, lambda x, y: _lerp(block.bottom(x, y), block.top(x, y), cz), (len(c), len(b)))
    for sheet in (block.nose, block.tail):
        solve(
            lambda y, z: ac * block.side(y, z), sheet,
            lambda x, y: _lerp(block.bottom(x, y), block.top(x, y), cn), (len(a), len(c)),
        )
    return _stitch(patches, block)


def _stitch(patches, field):
    """Joins the patches of the right half, adds the left half and pulls everything onto the formula."""
    points, quads, base = [], [], 0
    for grid, _ in patches:
        m, n = grid.shape[:2]
        points.append(grid.reshape(-1, 3))
        i, j = np.meshgrid(np.arange(m - 1), np.arange(n - 1), indexing="ij")
        a = (base + i * n + j).ravel()
        quads.append(np.stack([a, a + 1, a + n + 1, a + n], axis=1))
        base += m * n
    p, q = np.concatenate(points), np.concatenate(quads)
    p, q = merge_close(p, q)
    middle = np.abs(p[:, 0]) < 1e-6
    p = field.project(p)
    p[middle, 0] = 0.0
    # Outward winding: compare with the formula.
    a, b, c, d = (p[q[:, k]] for k in range(4))
    face_n = np.cross(c - a, d - b)
    out = field.normal((a + b + c + d) / 4)
    wrong = (face_n * out).sum(1) < 0
    q[wrong] = q[wrong][:, ::-1]
    left = p * np.array([-1.0, 1.0, 1.0])
    p, q = merge_close(np.concatenate([p, left]), np.concatenate([q, (q + len(p))[:, ::-1]]))
    return p, q


def merge_close(points, faces, digits=4):
    """Welds vertices at the same place and drops faces that collapse."""
    key = np.round(points, digits) + 0.0
    _, first, inverse = np.unique(key, axis=0, return_index=True, return_inverse=True)
    faces = inverse.reshape(-1)[faces]
    ring = np.sort(faces, axis=1)
    good = (np.diff(ring, axis=1) > 0).all(axis=1)
    return points[first], faces[good]
