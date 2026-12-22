# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Building blocks for shoes.

The upper of a shoe is a band of leather between two closed lines: the outline of the sole and the edge of
the opening. `Upper` skins that band with smooth curves, so every point of the leather has an address
(p, h): p runs once around the shoe (0 = heel, 0.5 = toe, right side first), h goes up from sole to opening.
Overlays, seams, eyelets and laces are then placed by address and always sit on the surface.
"""

import numpy as np

import softlib as sl

tk = sl.tk


def closed_curve(nodes, values, p):
    """Smooth periodic interpolation of rows of `values` given at parameters `nodes` (0..1)."""
    nodes, values = np.asarray(nodes, float), np.asarray(values, float)
    values = values.reshape(len(nodes), -1)
    n = len(nodes)
    x = np.concatenate([nodes[-2:] - 1.0, nodes, nodes[:2] + 1.0])
    y = np.vstack([values[-2:], values, values[:2]])
    slope = np.zeros_like(y)
    for k in range(1, len(x) - 1):
        # Weighted mean of the neighbouring slopes: no overshoot with uneven spacing.
        a, b = x[k] - x[k - 1], x[k + 1] - x[k]
        slope[k] = ((y[k] - y[k - 1]) / a * b + (y[k + 1] - y[k]) / b * a) / (a + b)
    q = np.asarray(p, float) % 1.0
    i = np.clip(np.searchsorted(x, q, side="right") - 1, 1, n + 1)
    w = x[i + 1] - x[i]
    t = ((q - x[i]) / w)[..., None]
    w = w[..., None]
    return (
        (2 * t**3 - 3 * t**2 + 1) * y[i] + (t**3 - 2 * t**2 + t) * w * slope[i]
        + (-2 * t**3 + 3 * t**2) * y[i + 1] + (t**3 - t**2) * w * slope[i + 1]
    )


class Upper:
    """`rows` is a list of (p, sole point, opening point, start direction, end direction)."""

    def __init__(self, rows, bulge=None):
        self.nodes = [r[0] for r in rows]
        self.low = np.array([r[1] for r in rows], float)
        self.high = np.array([r[2] for r in rows], float)
        self.t0 = np.array([r[3] for r in rows], float)
        self.t1 = np.array([r[4] for r in rows], float)
        self.bulge = bulge

    def sole(self, p):
        return closed_curve(self.nodes, self.low, p)

    def opening(self, p):
        return closed_curve(self.nodes, self.high, p)

    def point(self, p, h):
        p, h = np.broadcast_arrays(np.asarray(p, float), np.asarray(h, float))
        a, b = self.sole(p), self.opening(p)
        u, v = closed_curve(self.nodes, self.t0, p), closed_curve(self.nodes, self.t1, p)
        t = h[..., None]
        t2 = t * t
        t3 = t2 * t
        return (2 * t3 - 3 * t2 + 1) * a + (t3 - 2 * t2 + t) * u + (-2 * t3 + 3 * t2) * b + (t3 - t2) * v

    def normal(self, p, h):
        """Outward normal."""
        p, h = np.broadcast_arrays(np.asarray(p, float), np.asarray(h, float))
        e = 1e-3
        dp = self.point(p + e, h) - self.point(p - e, h)
        dh = self.point(p, np.clip(h + e, 0, 1)) - self.point(p, np.clip(h - e, 0, 1))
        n = np.cross(dp, dh)
        return n / np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-9)

    def at(self, p, h, out=0.0):
        """Point `out` centimetres above the surface."""
        out = np.asarray(out, float)
        return self.point(p, h) + self.normal(p, h) * (out[..., None] if out.ndim else out)

    # ---- parts ------------------------------------------------------------------------------

    def shell(self, name, slot, color, across=20, around=170, outer=0.0, inner=0.35, top=1.0, puff=None, lining=None):
        """The leather itself, with a lining on the inside (a second material) and a rolled edge at the
        opening. `puff(p)` is extra padding of the collar."""
        p = np.linspace(0, 1, around, endpoint=False)
        h = np.linspace(0.0, top, across)
        gh, gp = np.meshgrid(h, p, indexing="ij")
        pad = 0.0 if puff is None else puff(gp) * sl.smoothstep(0.62, 0.9, gh) * (1.0 - 0.55 * sl.smoothstep(0.94, 1.0, gh))
        outside = self.at(gp, gh, outer + pad)
        inside = self.at(gp[::-1], gh[::-1], -inner - 0.6 * (pad[::-1] if puff is not None else 0.0))
        rim = self.at(p, np.full(around, top), (outer - inner) / 2 + 0.0) + np.array([0, 0, 0.5 * (outer + inner)])
        loops = np.concatenate([outside, rim[None], inside])
        verts, faces = sl.skin(loops, wrap=True)
        slots = np.zeros(len(faces), int)
        slots[across * around:] = 1
        obj = sl.make_mesh(name, verts, faces, face_slots=([(slot, color), lining or (slot, color)], slots))
        uv_u = np.tile(p * 58.0, len(loops))
        lengths = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(loops, axis=0), axis=2).mean(axis=1))])
        sl.set_uv(obj, np.stack([uv_u, np.repeat(lengths, around)], -1))
        return obj

    def patch(self, name, border, slot, color=None, thick=0.16, count=(40, 12), seams=0.0, stitch=None, base=0.0):
        """An overlay glued on: `border` is (bottom, right, top, left), each a list of (p, h) addresses, all
        running the same way as (a: 0..1 along bottom/top, b: 0..1 along left/right)."""
        na, nb = count
        a, b = np.linspace(0, 1, na), np.linspace(0, 1, nb)

        def line(points, t):
            points = np.asarray(points, float)
            s = np.linspace(0, 1, len(points))
            return np.stack([smooth_interp(t, s, points[:, k]) for k in (0, 1)], -1)

        bottom, right, top, left = (line(border[0], a), line(border[1], b), line(border[2], a), line(border[3], b))
        ga, gb = np.meshgrid(a, b, indexing="ij")
        ga, gb = ga[..., None], gb[..., None]
        address = (
            (1 - gb) * bottom[:, None] + gb * top[:, None] + (1 - ga) * left[None] + ga * right[None]
            - ((1 - ga) * (1 - gb) * bottom[0] + ga * (1 - gb) * bottom[-1] + (1 - ga) * gb * top[0] + ga * gb * top[-1])
        )
        flat = self.at(address[..., 0], address[..., 1], base)
        normal = self.normal(address[..., 0], address[..., 1])
        # Rounded edge: the outermost row is sunk, the next one half way up.
        height = np.full((na, nb), thick)
        for d, share in ((0, -0.35), (1, 0.78)):
            height[d, :] = np.minimum(height[d, :], thick * share)
            height[-1 - d, :] = np.minimum(height[-1 - d, :], thick * share)
            height[:, d] = np.minimum(height[:, d], thick * share)
            height[:, -1 - d] = np.minimum(height[:, -1 - d], thick * share)
        # Pull the second row close to the edge so the rounding is tight.
        flat = tighten(flat, 0.1)
        verts = flat + normal * height[..., None]
        faces = sl.grid_faces(na, nb)
        obj = sl.make_mesh(name, verts.reshape(-1, 3), faces, slot, color)
        # Outside must point away from the shoe.
        if (sl.vertex_normals(verts.reshape(-1, 3), faces) * normal.reshape(-1, 3)).sum() < 0:
            sl.flip(obj)
        along = np.linalg.norm(np.diff(flat, axis=0), axis=2).mean(axis=1)
        across = np.linalg.norm(np.diff(flat, axis=1), axis=2).mean(axis=0)
        u, v = np.concatenate([[0], np.cumsum(along)]), np.concatenate([[0], np.cumsum(across)])
        gu, gv = np.meshgrid(u, v, indexing="ij")
        sl.set_uv(obj, np.stack([gu, gv], -1))
        made = [obj]
        if stitch:
            made.append(self.stitches(name + "Stitch", address, (u[-1], v[-1]), stitch, base + thick, seams or 0.32))
        return made

    def stitches(self, name, address, size, color, out, inset):
        """A row of thread all around a patch, `inset` cm from its edge."""
        da, db = inset / size[0], inset / size[1]
        t = np.linspace(0, 1, 60)
        loop = np.concatenate([
            np.stack([da + (1 - 2 * da) * t, np.full(60, db)], -1),
            np.stack([np.full(60, 1 - da), db + (1 - 2 * db) * t], -1),
            np.stack([1 - da - (1 - 2 * da) * t, np.full(60, 1 - db)], -1),
            np.stack([np.full(60, da), 1 - db - (1 - 2 * db) * t], -1),
        ])
        spots = bilinear(address, loop)
        points = self.at(spots[:, 0], spots[:, 1], out)
        normals = self.normal(spots[:, 0], spots[:, 1])
        return stitch_line(name, points, normals, color)


def smooth_interp(t, s, y):
    """Smooth curve through a few points (Catmull-Rom with end slopes)."""
    if len(s) < 3:
        return np.interp(t, s, y)
    m = np.gradient(y, s)
    i = np.clip(np.searchsorted(s, t, side="right") - 1, 0, len(s) - 2)
    w = s[i + 1] - s[i]
    u = (t - s[i]) / w
    return (
        (2 * u**3 - 3 * u**2 + 1) * y[i] + (u**3 - 2 * u**2 + u) * w * m[i]
        + (-2 * u**3 + 3 * u**2) * y[i + 1] + (u**3 - u**2) * w * m[i + 1]
    )


def bilinear(grid, at):
    na, nb = grid.shape[:2]
    a, b = np.clip(at[:, 0], 0, 1) * (na - 1), np.clip(at[:, 1], 0, 1) * (nb - 1)
    i, j = np.minimum(a.astype(int), na - 2), np.minimum(b.astype(int), nb - 2)
    fa, fb = (a - i)[:, None], (b - j)[:, None]
    return (grid[i, j] * (1 - fa) * (1 - fb) + grid[i + 1, j] * fa * (1 - fb) + grid[i, j + 1] * (1 - fa) * fb + grid[i + 1, j + 1] * fa * fb)


def tighten(grid, width):
    """Moves the rows next to the border to `width` cm from it."""
    grid = grid.copy()
    for axis in (0, 1):
        g = np.swapaxes(grid, 0, axis)
        for edge, next_ in ((0, 1), (-1, -2)):
            step = g[next_] - g[edge]
            length = np.maximum(np.linalg.norm(step, axis=-1, keepdims=True), 1e-6)
            g[next_] = g[edge] + step * np.minimum(width / length, 1.0)
    return grid


def stitch_line(name, points, normals, color, length=0.34, gap=0.2, thick=0.075, closed=False):
    """Thread along a line: short rounded bars that dive into the cloth at both ends."""
    points = np.asarray(points, float)
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
    count = max(1, int(along[-1] / (length + gap)))
    starts = np.arange(count) * (along[-1] / count)
    at = lambda s, what: np.stack([np.interp(s, along, what[:, k]) for k in range(3)], -1)
    verts, faces = [], []
    mids = [(0.0, -0.5), (0.5, 0.8), (1.0, -0.5)]
    stations = [(at(starts + length * t, points), at(starts + length * t, normals), up) for t, up in mids]
    direction = stations[-1][0] - stations[0][0]
    direction /= np.maximum(np.linalg.norm(direction, axis=1, keepdims=True), 1e-9)
    for k, (p, n, up) in enumerate(stations):
        n = n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
        side = np.cross(direction, n)
        w = thick * (0.62 if k == 1 else 0.45)
        centre = p + n * (thick * up * 0.6)
        verts += [centre + side * w - n * thick * 0.3, centre + n * thick * 0.5, centre - side * w - n * thick * 0.3]
    verts = np.stack(verts, 1)  # (count, 9, 3)
    for k in range(2):
        for a, b in ((0, 1), (1, 2)):
            faces.append((k * 3 + a, k * 3 + b, k * 3 + 3 + b, k * 3 + 3 + a))
    faces = np.array(faces)
    all_faces = (faces[None] + np.arange(count)[:, None, None] * 9).reshape(-1, 4)
    obj = sl.make_mesh(name, verts.reshape(-1, 3), all_faces, "Canvas", color)
    if (sl.vertex_normals(verts.reshape(-1, 3), all_faces).reshape(count, 9, 3)[:, 1] * at(starts, normals)).sum() < 0:
        sl.flip(obj)
    tk.uv_cm(obj)
    return obj


def eyelet(name, centre, normal, radius=0.3, wire=0.09, slot="BrushedSteel", color=None):
    a = np.linspace(0, 2 * np.pi, 15)[:-1]
    n = np.asarray(normal, float)
    side = np.cross(n, [0.0, 0.0, 1.0] if abs(n[2]) < 0.9 else [1.0, 0.0, 0.0])
    side /= np.linalg.norm(side)
    up = np.cross(n, side)
    ring = np.asarray(centre) + radius * (np.cos(a)[:, None] * side + np.sin(a)[:, None] * up)
    return sl.tube_object(name, ring, wire, 6, slot, color, closed=True)


# ---------------------------------------------------------------------------------------------
# Soles


def outline_polygon(points, x, y):
    """Which points (x, y) are inside a closed line."""
    px, py = points[:, 0], points[:, 1]
    qx, qy = np.roll(px, -1), np.roll(py, -1)
    x, y = np.asarray(x, float)[..., None], np.asarray(y, float)[..., None]
    crosses = ((py > y) != (qy > y)) & (x < (qx - px) * (y - py) / np.where(qy == py, 1e-9, qy - py) + px)
    return crosses.sum(axis=-1) % 2 == 1


def offset_line(points, distance):
    """Moves a closed counter-clockwise line outwards. Going far inwards it is smoothed on the way, so tight
    curves do not cross themselves."""
    while distance < -0.9:
        points = _offset(points, -0.45)
        points = 0.5 * points + 0.25 * (np.roll(points, 1, axis=0) + np.roll(points, -1, axis=0))
        distance += 0.45
    return _offset(points, distance)


def _offset(points, distance):
    step = np.roll(points, -1, axis=0) - np.roll(points, 1, axis=0)
    normal = np.stack([step[:, 1], -step[:, 0]], -1)
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
    return points + normal * distance


def sole(name, line, levels, bend, slot, color, face_slots=None):
    """A slab around a closed counter-clockwise (x, y) line. `levels` are (height, outward offset[, slot index])
    from bottom to top; `bend(y)` lifts it (toe spring)."""
    loops = []
    for z, out, *_ in levels:
        ring = offset_line(line, out)
        loops.append(np.column_stack([ring, z + bend(ring[:, 1])]))
    verts, faces = sl.skin(np.array(loops), first_cap=True, last_cap=True)
    m = len(line)
    if face_slots:
        index = np.zeros(len(faces), int)
        for k in range(len(levels) - 1):
            index[k * m:(k + 1) * m] = levels[k][2] if len(levels[k]) > 2 else 0
        index[(len(levels) - 1) * m] = levels[0][2] if len(levels[0]) > 2 else 0
        index[(len(levels) - 1) * m + 1] = levels[-1][2] if len(levels[-1]) > 2 else 0
        obj = sl.make_mesh(name, verts, faces, face_slots=(face_slots, index))
    else:
        obj = sl.make_mesh(name, verts, faces, slot, color)
    tk.uv_cm(obj)
    return obj


def tread(name, line, bend, slot, color, pitch=1.35, depth=0.28, inset=0.35, z=0.0):
    """Zigzag bars under the sole, cut off at its outline."""
    inner = offset_line(line, -inset)
    lo, hi = inner.min(axis=0), inner.max(axis=0)
    parts_v, parts_f = [], []
    base = 0
    ys = np.arange(lo[1] + 0.3, hi[1] - 0.2, pitch)
    for y0 in ys:
        xs = np.linspace(lo[0], hi[0], 29)
        zig = y0 + 0.42 * pitch * np.abs(((xs / 2.4) % 1.0) * 2 - 1)
        keep = outline_polygon(inner, xs, zig) & outline_polygon(inner, xs, zig + pitch * 0.45)
        if keep.sum() < 3:
            continue
        x, y = xs[keep], zig[keep]
        w = pitch * 0.30
        rows = []
        for dy, dz in ((-w, 0.0), (-w * 0.7, -depth), (w * 0.7, -depth), (w, 0.0)):
            rows.append(np.column_stack([x, y + w + dy, z + dz + bend(y)]))
        rows = np.array(rows)
        n = len(x)
        parts_v.append(rows.reshape(-1, 3))
        for k in range(3):
            for i in range(n - 1):
                parts_f.append((base + k * n + i, base + (k + 1) * n + i, base + (k + 1) * n + i + 1, base + k * n + i + 1))
        for i in (0, n - 1):
            q = [base + k * n + i for k in range(4)]
            parts_f.append(tuple(q if i == 0 else q[::-1]))
        base += 4 * n
    obj = sl.make_mesh(name, np.vstack(parts_v), parts_f, slot, color, smooth=False)
    tk.uv_cm(sl.recalc_open_down(obj))
    return obj
