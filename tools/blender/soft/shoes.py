# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Slipper, pool slide, flip-flop and rubber boots. Toe = +Y in Blender = -Z in the game.

* `slipper`: a fleece cave, open towards -Y (+Z in the game).
* `slide_sandal`: a road under a wide strap.
* `flip_flop`: a ramp of worn foam; the toe post has popped out, so the straps stand up as an arch.
* `boot_standing`, `boot_lying`: the second one is a rubber tunnel, open towards -Y, its foot points to +X.

`tools/game model soft/shoes --preview [-- name name]`
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import footwear as fw  # noqa: E402
import softlib as sl  # noqa: E402
from sneaker import ROWS  # noqa: E402

tk = sl.tk


def foot_line(width, length, count=96):
    """The outline of a right foot, `width` x `length`, centred, counter-clockwise."""
    p = np.linspace(0, 1, count, endpoint=False)
    line = fw.closed_curve([r[0] for r in ROWS], [r[1] for r in ROWS], p)
    lo, hi = line.min(axis=0), line.max(axis=0)
    return (line - (lo + hi) / 2) / (hi - lo) * [width, length]


def sides(line, ys):
    """Left and right x of an outline at heights ys."""
    a, b = line, np.roll(line, -1, axis=0)
    left, right = np.empty(len(ys)), np.empty(len(ys))
    for k, y in enumerate(np.clip(ys, line[:, 1].min() + 1e-3, line[:, 1].max() - 1e-3)):
        cross = (a[:, 1] - y) * (b[:, 1] - y) <= 0
        t = (y - a[cross, 1]) / np.where(b[cross, 1] == a[cross, 1], 1e-9, b[cross, 1] - a[cross, 1])
        x = a[cross, 0] + t * (b[cross, 0] - a[cross, 0])
        left[k], right[k] = x.min(), x.max()
    return left, right


def warp(objects, func):
    """Sends every vertex through `func(points)`."""
    for obj in objects:
        sl.set_vertices(obj, func(sl.vertices(obj)))


def arch(line, ys, heights, base, across=27, power=2.3):
    """A vault over a sole: grid (len(ys), across, 3) from the right edge over the top to the left edge."""
    left, right = sides(line, ys)
    a = np.linspace(0, np.pi, across)
    c, s = np.cos(a), np.sin(a)
    c, s = np.sign(c) * np.abs(c) ** (2 / power), np.abs(s) ** (2 / power)
    mid, half = (left + right) / 2, (right - left) / 2
    x = mid[:, None] + half[:, None] * c
    z = base + (np.asarray(heights) - base)[:, None] * s
    return np.stack([x, np.repeat(ys[:, None], across, 1), z], -1)


def closed_sheet(name, grid, thick, outside, inside, uv_scale=1.0):
    """A curved sheet with a body: outside and lining in two materials."""
    nu, nv = grid.shape[:2]
    faces = sl.grid_faces(nu, nv)
    verts = grid.reshape(-1, 3)
    if (sl.vertex_normals(verts, faces) * (verts - verts.mean(axis=0) + [0, 0, 2.0])).sum() < 0:
        faces = faces[:, ::-1]
    both, every, front = sl.thicken(verts, faces, 0.0, thick)
    slots = np.where((every >= front).all(axis=1), 1, 0)
    obj = sl.make_mesh(name, both, every, face_slots=([outside, inside], slots))
    u = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(grid, axis=0), axis=2).mean(axis=1))])
    v = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(grid, axis=1), axis=2).max(axis=0))])
    gu, gv = np.meshgrid(u, v, indexing="ij")
    uv = np.stack([gu, gv], -1).reshape(-1, 2) * uv_scale
    return sl.set_uv(obj, np.vstack([uv, uv]))


def finish(name, parts, views):
    obj = tk.join("Shoe", parts)
    sl.report([obj], name)
    tk.shade(obj, 45)
    tk.export("soft/" + name)
    if tk.wants_preview():
        for k, (eye, target, fov) in enumerate(views):
            sl.shoot(f"{name}_{k}", eye, target, fov)


# ---------------------------------------------------------------------------------------------


def slipper(name="slipper", left=False):
    sl.start()
    blue, cream, amber = "#5d7196", "#efe6d2", "#f0b13c"
    line = foot_line(9.6, 26.0)
    top = 0.95
    levels = [(0.0, -0.35), (0.06, -0.06), (0.3, 0.05), (0.62, 0.05), (0.82, -0.02), (top, -0.3), (top, -1.2)]
    parts = [fw.sole("Sole", line, levels, lambda y: 0 * y, "SneakerRubber", "#4a3b33")]
    # The fleece footbed, pressed down by years of feet.
    ring = [(top - 0.1, -0.25), (top + 0.25, -0.35), (top + 0.33, -0.8), (top + 0.28, -1.8), (top + 0.22, -3.0)]
    bed = fw.sole("Footbed", line, ring, lambda y: 0 * y, "Terry", cream)
    parts.append(bed)
    # The upper: a vault from the mouth to the toe.
    end = line[:, 1].max() - 0.05
    t = np.sin(np.linspace(0, np.pi / 2, 26))
    ys = -1.6 + (end + 1.6) * t
    closing = np.sqrt(np.clip(1 - np.clip((ys - 5.0) / (end + 0.02 - 5.0), 0, 1) ** 2.4, 0.0, 1))
    heights = top + (np.interp(ys, [-1.6, 0.5, 4.0, 9.0], [6.25, 6.0, 5.5, 4.9]) - top) * closing
    grid = arch(fw.offset_line(line, -0.1), ys, heights, top - 0.15, 33)
    # Soft cloth sags and wrinkles across the instep.
    n = sl.vertex_normals(grid.reshape(-1, 3), sl.grid_faces(*grid.shape[:2])).reshape(grid.shape)
    n *= np.sign((n[..., 2]).sum())
    wrinkle = 0.22 * sl.fbm(grid / [5.0, 1.6, 4.0], 3, seed=4) + 0.1 * sl.fbm(grid / 1.7, 2, seed=8)
    grid = grid + n * (wrinkle * sl.smoothstep(end, end - 3.0, grid[..., 1]))[..., None]
    upper = closed_sheet("Upper", grid, 0.42, ("Knit", blue), ("Terry", cream))
    parts.append(upper)
    # A roll of fleece around the mouth.
    mouth = grid[0]
    roll = sl.tube_object("Cuff", sl.resample(mouth, 56), 0.62, 14, "Terry", cream)
    parts.append(sl.ruffle(roll, 0.55, 0.13, 3))
    # Whipped seam where cloth meets sole.
    rim = fw.offset_line(line, 0.03)
    rim = rim[(rim[:, 1] > -0.8)]
    start = np.argmin(np.where(rim[:, 0] > 0, rim[:, 1], 99))
    rim = np.roll(rim, -start, axis=0)
    seam = np.column_stack([rim, np.full(len(rim), top - 0.02)])
    out = seam - np.array([0.0, 3.0, top])
    out[:, 2] = 1.2
    parts.append(fw.stitch_line("Whip", seam, out, amber, length=0.42, gap=0.3, thick=0.12))
    # Moon and stars, sewn on.
    spots = [("Moon", sl.crescent(1.45), (-0.3, 4.4, 9.0)), ("Star", sl.star(5, 0.55, 0.26), (1.35, 6.0, 9.0)), ("Star", sl.star(5, 0.42, 0.2, 20), (1.9, 3.6, 9.0)),
             ("Star", sl.star(5, 0.36, 0.17, 40), (-1.6, 7.0, 9.0))]
    for shape, outline, at in spots:
        felt = sl.flat_shape(shape, outline, 0.14, "Canvas", amber, edge=0.4)
        parts.append(sl.project(felt, upper, at, (1.0, 0.0, 0.0), (0.0, 1.0, 0.15), 0.02))

    def press(v):
        # Trodden flat at the heel, so a car can drive in.
        v = v.copy()
        v[:, 2] *= 0.32 + 0.68 * sl.smoothstep(-13.1, -8.0, v[:, 1])
        return v

    warp(parts, press)
    sl.copy_solid([upper], "Fabric", 1100, "roof")
    sl.top_solid([parts[0], bed], "Fabric", 1.3, 0, tag="floor")
    if left:
        sl.mirror_all()
    finish(name, parts, [((22, -26, 11), (0, 1, 2.5), 34), ((3, -30, 3.2), (0, 0, 2.6), 26), ((-20, 26, 10), (0, 2, 2.5), 32)])


def slide_sandal():
    sl.start()
    navy, white, coral = "#2f3b4c", "#f2efe6", "#ef5b4c"
    line = foot_line(9.8, 26.0)
    thickness = lambda y: 0.42 + 1.15 * sl.smoothstep(-13.2, -7.0, y) * sl.smoothstep(13.2, 8.5, y)
    levels = [(0.0, -0.25), (0.05, 0.0), (0.2, 0.1), (0.42, 0.1, 1), (0.46, 0.02, 1), (0.52, 0.02), (0.56, 0.1), (0.9, 0.08), (1.0, -0.12), (0.98, -0.5), (0.86, -0.9), (0.84, -2.2)]
    sole = fw.sole("Sole", line, levels, lambda y: 0 * y, None, None, [("SneakerRubber", navy), ("SneakerRubber", coral)])

    def shape(v):
        v = v.copy()
        v[:, 2] *= thickness(v[:, 1])
        return v

    warp([sole], shape)
    parts = [sole]
    # Massage bumps on the footbed.
    bumps_v, bumps_f = [], []
    inner = fw.offset_line(line, -1.35)
    a = np.linspace(0, 2 * np.pi, 8, endpoint=False)
    for i, y in enumerate(np.arange(-11.0, 11.6, 0.86)):
        for x in np.arange(-4.4, 4.5, 0.86) + (0.43 if i % 2 else 0.0):
            if not fw.outline_polygon(inner, x, y):
                continue
            base = len(bumps_v)
            z = 0.84 * thickness(y)
            for r, h in ((0.24, -0.02), (0.17, 0.1)):
                bumps_v += [(x + r * np.cos(q), y + r * np.sin(q), z + h) for q in a]
            bumps_v.append((x, y, z + 0.13))
            bumps_f += [(base + k, base + (k + 1) % 8, base + 8 + (k + 1) % 8, base + 8 + k) for k in range(8)]
            bumps_f += [(base + 8 + k, base + 8 + (k + 1) % 8, base + 16) for k in range(8)]
    bumps = sl.make_mesh("Bumps", bumps_v, bumps_f, "SneakerRubber", navy)
    tk.uv_cm(bumps)
    parts.append(bumps)
    # The wide strap: longer at the sides than on top.
    across = 41
    v = np.linspace(-1, 1, across)
    rows = np.linspace(0, 1, 17)
    front, back = 8.6 - 1.7 * (1 - v**2), -1.6 + 1.6 * (1 - v**2)
    grid = np.empty((len(rows), across, 3))
    for k, t in enumerate(rows):
        ys = back + (front - back) * t
        for j, y in enumerate(ys):
            left, right = sides(fw.offset_line(line, -0.05), np.array([y]))
            angle = (1 - (v[j] + 1) / 2) * np.pi
            mid, half = (left[0] + right[0]) / 2, (right[0] - left[0]) / 2
            c, s = np.cos(angle), np.sin(angle)
            height = 6.9 - 0.075 * (y - 1.0)
            grid[k, j] = (mid + half * np.sign(c) * abs(c) ** (2 / 2.4), y, 0.25 + (height - 0.25) * s ** (2 / 2.4))
    strap = closed_sheet("Strap", grid, 0.5, ("SneakerRubber", navy), ("Terry", "#8f9bab"))
    parts.append(strap)
    # Raised stripes along the strap and a badge.
    n = sl.vertex_normals(grid.reshape(-1, 3), sl.grid_faces(len(rows), across)).reshape(grid.shape)
    n *= np.sign(n[..., 2].sum())
    for at, color in ((2, white), (14, white)):
        path = grid[at] + n[at] * 0.04
        parts.append(sl.ribbon_object("Stripe", path[1:-1], (0.0, 1.0, 0.0), 0.62, 0.16, "SneakerRubber", color))
    badge = sl.flat_shape("Badge", sl.disc(1.75, 30), 0.12, "SneakerRubber", coral, edge=0.5)
    parts.append(sl.project(badge, strap, (0.0, 3.6, 12.0), (1, 0, 0), (0, 1, 0), 0.0))
    fish = [(-1.15, 0.0), (-0.75, 0.42), (-0.1, 0.6), (0.45, 0.35), (0.72, 0.1), (1.15, 0.5), (1.02, 0.0), (1.15, -0.5), (0.72, -0.1), (0.45, -0.35), (-0.1, -0.6), (-0.75, -0.42)]
    parts.append(sl.project(sl.flat_shape("Fish", fish, 0.12, "SneakerRubber", white, edge=0.4), strap, (0.0, 3.6, 12.0), (1, 0, 0), (0, 1, 0), 0.12))
    sl.copy_solid([strap], "Rubber", 700, "strap")
    sl.top_solid([sole], "Rubber", 1.2, 1, tag="sole")
    finish("slide_sandal", parts, [((24, -22, 11), (0, 1, 2.5), 34), ((2, -30, 4.5), (0, 0, 3.0), 26)])


def flip_flop():
    sl.start()
    teal, sand, sun, dark = "#2fa7a0", "#f4ead2", "#ff9d3b", "#1f3d4a"
    line = foot_line(9.6, 26.0)

    def lift(y):
        # The toe curls up into a small kicker; the heel lies flat and is worn thin.
        return 0.016 * np.maximum(np.asarray(y, float) - 3.0, 0.0) ** 2

    def thickness(y):
        return 0.3 + 0.7 * sl.smoothstep(-13.2, -4.0, y)

    foam, stripe, tread = 0, 1, 2
    levels = [(0.0, -0.3, tread), (0.05, 0.0, tread), (0.42, 0.06, tread), (0.46, -0.02, stripe), (0.52, -0.02, stripe), (0.56, 0.06, stripe), (0.92, 0.06, stripe),
              (0.96, -0.02, foam), (1.02, -0.02, foam), (1.06, 0.06, foam), (1.58, 0.04, foam), (1.7, -0.12, foam), (1.7, -0.7, foam), (1.62, -2.0, foam), (1.6, -3.2, foam)]
    sole = fw.sole("Sole", line, levels, lambda y: 0 * y, None, None, [("SneakerRubber", teal), ("SneakerRubber", sand), ("SneakerRubber", dark)])

    def shape(v):
        v = v.copy()
        v[:, 2] = v[:, 2] * thickness(v[:, 1]) + lift(v[:, 1])
        return v

    parts = [sole]
    # Printed waves: raised lines across the footbed.
    inner = fw.offset_line(line, -1.0)
    for k, y0 in enumerate(np.arange(-10.6, 10.5, 1.5)):
        xs = np.linspace(-4.6, 4.6, 60)
        ys = y0 + 0.32 * np.sin(xs * 2.4 + k)
        keep = fw.outline_polygon(inner, xs, ys)
        if keep.sum() > 8:
            path = np.column_stack([xs[keep], ys[keep], np.full(keep.sum(), 1.67)])
            parts.append(sl.tube_object("Wave", path[::2], 0.11, 6, "SneakerRubber", sand if k % 2 else teal, flat=0.3))
    warp(parts, shape)
    # The straps: from both sides to the toe post, which has popped out of its hole.
    deck = lambda x, y: float(1.64 * thickness(y) + lift(y))
    for side in (-1, 1):
        x0 = float(sides(line, np.array([-3.2]))[(side + 1) // 2][0]) - 0.95 * side
        points = [(x0, -3.2, deck(0, -3.2) - 0.5), (x0 * 1.12, -2.9, 2.7), (x0 * 1.08, -1.7, 4.8), (x0 * 0.62, 0.7, 6.6), (x0 * 0.2, 3.1, 7.1), (0.0, 4.5, 6.9)]
        path = sl.spline(points, 34)
        t = np.linspace(0, 1, len(path))
        width = np.interp(t, [0, 0.12, 0.45, 0.8, 1.0], [0.55, 0.75, 1.0, 0.75, 0.5])
        normal_out = np.stack([np.full(len(path), side * 1.0), np.zeros(len(path)), np.linspace(0.2, 2.2, len(path))], -1)
        tangent = np.gradient(path, axis=0)
        across = np.cross(tangent, normal_out)
        across /= np.linalg.norm(across, axis=1, keepdims=True)
        out = np.cross(across, tangent)
        out /= np.linalg.norm(out, axis=1, keepdims=True)
        ring = sl.ellipse(1.0, 1.0, 12, 2.6)
        loops = path[:, None] + across[:, None] * ring[None, :, :1] * width[:, None, None] + out[:, None] * ring[None, :, 1:] * 0.27
        verts, faces = sl.skin(loops, True, True)
        strap = sl.recalc(sl.make_mesh("Strap", verts, faces, "SneakerRubber", sun))
        tk.uv_cm(strap)
        parts.append(strap)
    post = sl.spline([(0.0, 4.2, 7.0), (0.0, 5.2, 6.75), (0.05, 5.9, 5.9), (0.15, 6.1, 4.9)], 14)
    parts.append(sl.tube_object("Post", post, lambda t: 0.42 - 0.12 * t, 12, "SneakerRubber", sun))
    plug = tk.cylinder("Plug", 0.85, 0.3, (0.17, 6.12, 4.72), sides=20, slot="SneakerRubber", color=sun, bevel=0.08)
    tk.uv_cm(plug)
    parts.append(plug)
    hole = tk.cylinder("Hole", 0.42, 0.05, (0.0, 8.2, deck(0, 8.2) + 0.0), sides=18, slot="SneakerRubber", color=dark)
    tk.uv_cm(hole)
    parts.append(hole)
    sl.top_solid([sole], "Rubber", 1.0, 1, tag="sole")
    sl.copy_solid([o for o in parts if o.name.startswith("Strap")], "Rubber", 260, "straps")
    finish("flip_flop", parts, [((22, -24, 11), (0, 1, 2.5), 34), ((3, -30, 4.5), (0, 0, 2.5), 26)])


# ---------------------------------------------------------------------------------------------


def boot_parts():
    """A yellow rubber boot standing on z = 0. Returns (all parts, the thin rubber shell)."""
    yellow, cream, gum, lining = "#f0b414", "#f6efdc", "#8a5a34", "#5c7fa3"
    # Cross-sections from the top of the leg to the toe: front (y, z), back (y, z), half width. Around the ankle
    # they fan out. The foot goes below the sole and is cut off flat there.
    stations = [
        (-0.7, 25.0, -12.1, 25.0, 5.05), (-0.8, 21.0, -12.0, 21.0, 4.95), (-1.0, 17.0, -11.8, 16.6, 4.75), (-1.2, 14.0, -11.5, 12.4, 4.5),
        (-0.9, 11.8, -11.5, 8.6, 4.3), (0.0, 10.4, -12.3, 4.8, 4.35), (1.2, 9.5, -11.6, 0.2, 4.4), (2.6, 8.9, -5.0, -0.3, 4.45), (4.6, 8.3, 0.5, -0.3, 4.6),
        (6.8, 7.75, 4.5, -0.3, 4.8), (8.8, 7.1, 7.8, -0.2, 4.65), (10.6, 6.2, 10.4, 0.2, 4.0), (12.0, 5.0, 12.2, 1.0, 2.8), (12.8, 4.0, 12.9, 2.2, 1.5), (13.05, 3.2, 13.05, 3.0, 0.05),
    ]
    fine = sl.refine(np.array(stations)[:, None].repeat(2, 1), 58, 2)[:, 0]
    top, back, half_x = fine[:, :2], fine[:, 2:4], np.maximum(fine[:, 4], 0.02)
    spine = (top + back) / 2
    m = 56
    ring = sl.ellipse(1.0, 1.0, m, 2.25)
    loops = np.empty((len(spine), m, 3))
    loops[..., 0] = ring[:, 0] * half_x[:, None] - 0.35 * sl.smoothstep(2.0, 12.0, spine[:, :1])
    loops[..., 1:] = spine[:, None] + ring[None, :, 1:] * ((top - back) / 2)[:, None]
    loops[..., 2] = np.maximum(loops[..., 2], 1.7)
    grid_n = sl.vertex_normals(loops.reshape(-1, 3), sl.grid_faces(len(spine), m, wrap_v=True)).reshape(loops.shape)
    if (grid_n[:5, :, :2] * (loops[:5, :, :2] - loops[:5].mean(axis=1, keepdims=True)[..., :2])).sum() < 0:
        grid_n = -grid_n
    # Creases across the ankle, where the boot bends.
    along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(top, axis=0), axis=1))])
    front = sl.smoothstep(-0.1, 0.8, ring[:, 1])
    crease = np.zeros(loops.shape[:2])
    for at, depth in ((11.2, 0.3), (13.0, 0.42), (14.9, 0.34)):
        wave = at + 0.45 * np.sin(ring[:, 0] * 2.2 + at)
        away = along[:, None] - wave[None]
        crease += (0.4 * depth * np.exp(-(((away - 0.85) / 0.5) ** 2)) - depth * np.exp(-((away / 0.42) ** 2))) * front[None]
    inner = loops + grid_n * (np.minimum(crease, 0.0) - 0.36)[..., None]
    inner[..., 2] = np.maximum(inner[..., 2], 2.05)
    loops = loops + grid_n * crease[..., None]
    # Outside, rolled rim, inside.
    rim = loops[0] - grid_n[0] * 0.18 + [0, 0, 0.16]
    stop = len(spine) - 5
    every = np.concatenate([loops[::-1], rim[None], inner[:stop]])
    verts, faces = sl.skin(every, True, True)
    slots = np.zeros(len(faces), int)
    slots[len(spine) * m: len(faces) - 2] = 1
    slots[-1] = 1
    shell = sl.make_mesh("Shell", verts, faces, face_slots=([("ColorPlastic", yellow), ("Canvas", lining)], slots))
    lengths = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(every, axis=0), axis=2).mean(axis=1))])
    sl.set_uv(shell, np.stack([np.tile(np.linspace(0, 32, m), len(every)), np.repeat(lengths, m)], -1))
    shell = sl.recalc(shell)
    parts = [shell]

    # Bands of thicker rubber: at the top, a cream stripe below, and one at the ankle.
    for z0, z1, out, color in ((24.95, 23.5, 0.16, yellow), (22.9, 22.1, 0.12, cream), (21.7, 21.35, 0.12, cream)):
        ks = np.nonzero((spine[:, 1] <= z0 + 0.6) & (spine[:, 1] >= z1 - 0.6))[0]
        rows = [np.array([np.interp(z, spine[ks][::-1, 1], loops[ks][::-1, j, c]) for j in range(m) for c in range(3)]).reshape(m, 3) for z in (z0, z0 - 0.08, z1 + 0.08, z1)]
        push = [grid_n[ks[0]] * o for o in (-0.05, out, out, -0.05)]
        v_, f_ = sl.skin(np.array([r + q for r, q in zip(rows, push)])[::-1])
        band = sl.recalc(sl.make_mesh("Band", v_, f_, "ColorPlastic", color))
        tk.uv_cm(band)
        parts.append(band)
    # The mould line down the back of the leg, and two loops to pull.
    back = int(np.argmin(ring[:, 1]))
    parts.append(sl.tube_object("Seam", (loops[:, back] + grid_n[:, back] * 0.0)[1:30], 0.14, 6, "ColorPlastic", yellow))
    for side in (0, m // 2):
        base = loops[0, side]
        sign = np.sign(base[0])
        handle = sl.spline([(base[0] + sign * 0.05, base[1] - 1.2, 22.8), (base[0] + sign * 0.35, base[1] - 1.1, 25.2), (base[0] + sign * 0.2, base[1], 26.6), (base[0] + sign * 0.35, base[1] + 1.1, 25.2),
                            (base[0] + sign * 0.05, base[1] + 1.2, 22.8)], 26)
        parts.append(sl.ribbon_object("Pull", handle, (1.0, 0.0, 0.0), 0.32, 0.55, "ColorPlastic", cream))
    # Sole: a wide welt, a block heel and ribs.
    line = foot_line(9.7, 26.0) + [-0.15, 0.05]
    heel = lambda y: 0 * y
    levels = [(0.55, -0.2, 1), (0.62, 0.0, 1), (0.95, 0.05, 1), (1.0, 0.18), (1.45, 0.22), (1.6, 0.1), (1.72, -0.1), (2.3, -0.32), (2.42, -0.5), (2.42, -1.2)]
    parts.append(fw.sole("Welt", line, levels, heel, None, None, [("SneakerRubber", cream), ("SneakerRubber", gum)]))
    parts.append(fw.tread("Tread", line, heel, "SneakerRubber", gum, pitch=1.6, depth=0.55, inset=0.3, z=0.56))
    # Toe cap.
    ks = np.arange(int(np.argmax(spine[:, 0] > 8.2)), len(spine) - 1)
    cap = loops[ks] + grid_n[ks] * 0.14
    edge = loops[ks[0]] - grid_n[ks[0]] * 0.05
    v_, f_ = sl.skin(np.concatenate([edge[None], cap])[::-1], True)
    toe = sl.recalc(sl.make_mesh("Toe", v_, f_, "ColorPlastic", yellow))
    tk.uv_cm(toe)
    parts.append(toe)
    # A duck on the leg.
    duck = [(-1.7, 0.5), (-1.25, 0.95), (-1.2, 1.55), (-0.7, 1.95), (-0.15, 1.85), (0.15, 1.4), (0.05, 0.85), (0.6, 0.65), (1.3, 0.75), (1.95, 1.15), (1.85, 0.3), (1.4, -0.5), (0.5, -0.95),
            (-0.5, -0.9), (-1.15, -0.45), (-1.25, 0.1)]
    for sign in (-1, 1):
        flat = np.array(duck) * [sign, 1.0]
        felt = sl.flat_shape("Duck", sl.spline(np.vstack([flat, flat[:1]]), 61)[:-1], 0.12, "ColorPlastic", cream, edge=0.5)
        parts.append(sl.project(felt, shell, (sign * 0.0, -6.4, 17.2), (0.0, sign * 1.0, 0.0), (0, 0, 1), 0.0))
    return parts, shell


def boot_standing():
    sl.start()
    parts, _ = boot_parts()
    sl.copy_solid([o for o in parts if o.name.startswith(("Shell", "Welt"))], "Rubber", 1500)
    finish("boot_standing", parts, [((44, 26, 16), (0, 1, 11), 36), ((-30, -34, 9), (0, -2, 11), 40)])


def boot_lying():
    sl.start()
    parts, shell = boot_parts()
    turn, shift = sl.rest_on_floor([o for o in parts if not o.name.startswith("Pull")], down=(1.0, 0.0, 0.0), least_area=6.0)

    def lie(v):
        v = v @ turn.T + shift
        return np.column_stack([v[:, :2], np.maximum(v[:, 2], 0.1)])  # the lower loop is pressed flat

    warp([o for o in parts if o.name.startswith("Pull")], lie)
    for obj in parts:
        sl.turn(obj, "Z", -90.0)
    # The middle of the leg's mouth goes over x = 0, the mouth to y = -12.
    v = sl.vertices(shell)
    mouth = v[v[:, 1] < v[:, 1].min() + 1.0]
    shift = [-(mouth[:, 0].min() + mouth[:, 0].max()) / 2, -12.2 - v[:, 1].min(), 0.0]
    for obj in parts:
        sl.move(obj, shift)
    sl.copy_solid([o for o in parts if o.name.startswith(("Shell", "Welt"))], "Rubber", 1500)
    finish("boot_lying", parts, [((-20, -42, 14), (4, 0, 4), 36), ((3, -34, 5), (1, 0, 5), 32)])


ITEMS = {f.__name__: f for f in (slipper, slide_sandal, flip_flop, boot_standing, boot_lying)}
ITEMS["slipper_left"] = lambda: slipper("slipper_left", True)


def main():
    wanted = [a for a in sys.argv if a in ITEMS]
    for name in wanted or ITEMS:
        ITEMS[name]()


if __name__ == "__main__":
    main()
