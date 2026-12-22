# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Folded clothes that fill the open drawers of the dresser. `tools/game model soft/folded --preview [-- name]`

Cars drive over them, so the top is flat (bumps below 0.4) and the collision shape is one box. Only the upper
layer is modelled: the cardboard tunnel runs right below it. The front of the drawer is at -X."""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import footwear as fw  # noqa: E402
import softlib as sl  # noqa: E402

tk = sl.tk
TOP = 3.6  # height of the drivable top
WIDE = 25.2  # half the inner width of a drawer
FRONT_BOARD = 1.9  # thickness of the drawer's front, which ends 0.2 above the clothes
CREAM, RED, NAVY, MUSTARD = "#f1e7d2", "#b9473a", "#2c4366", "#e3a63a"


def lines(half, bend, step, fine):
    """Grid lines from -half to half, `fine` of them on each round edge, and the share of the full height that
    the edge has there."""
    a = np.linspace(0, np.pi / 2, fine)
    edge = bend * (1 - np.cos(a))[:-1]
    flat = np.linspace(-half + bend, half - bend, max(2, round((2 * half - 2 * bend) / step) + 1))
    at = np.concatenate([-half + edge, flat, half - edge[::-1]])
    return at, np.concatenate([np.sin(a)[:-1], np.ones(len(flat)), np.sin(a)[:-1][::-1]])


def fold(name, centre, half, slots, pick=None, bend=1.6, top=TOP, step=0.62, seed=0, shape=None, ruck=0.25, layer=0.95, fine=14):
    """A folded piece of clothing. `pick(row, column)` chooses the slot of a face, `shape(x, y)` adds height
    (coordinates from the middle), `layer` is the thickness of one layer as seen at the edges."""
    xs, high_x = lines(half[0], bend, step, fine)
    ys, high_y = lines(half[1], bend, step, fine)
    gx, gy = np.meshgrid(xs, ys, indexing="ij")
    high = high_x[:, None] * high_y[None]
    flat = np.stack([gx, gy, 0 * gx], -1)
    inside = sl.smoothstep(0.7, 1.0, high)
    creases = sl.ridged(flat / [11.0, 4.0, 1.0] + 7.3 * seed, 2, seed=seed) - 0.5
    z = top * high + inside * (ruck * (0.8 * sl.fbm(flat / [6.0, 5.0, 1.0], 3, seed=seed + 1) - 0.35 * np.clip(creases, 0, 1) - 0.4))
    if shape:
        z += inside * shape(gx, gy)
    # Layers of cloth show as grooves around the edge.
    groove = sum(np.exp(-(((z - (top - layer * k)) / 0.17) ** 2)) for k in (1, 2, 3))
    pull = 0.42 * groove * (1 - inside)
    x = gx - np.sign(gx) * pull * (1 - high_x[:, None])
    y = gy - np.sign(gy) * pull * (1 - high_y[None])
    # Nobody folds along a ruler.
    x = x + 0.45 * sl.fbm(flat[..., [1, 0, 2]] / [9.0, 60.0, 1.0] + seed, 2, seed=seed + 2)
    y = y + 0.4 * sl.fbm(flat / [10.0, 60.0, 1.0] + seed, 2, seed=seed + 3)
    grid = np.stack([x + centre[0], y + centre[1], z], -1)
    nu, nv = grid.shape[:2]
    index = np.array([[pick(i, j) if pick else 0 for j in range(nv - 1)] for i in range(nu - 1)]).ravel()
    obj = sl.make_mesh(name, grid.reshape(-1, 3), sl.grid_faces(nu, nv), face_slots=(slots, index))
    run = lambda at, h: np.concatenate([[0.0], np.cumsum(np.hypot(np.diff(at), top * np.diff(h)))])
    u, v = np.meshgrid(run(xs, high_x), run(ys, high_y), indexing="ij")
    return sl.set_uv(obj, np.stack([v, u], -1).reshape(-1, 2))


def neck(centre, size, width, color, slot, ribs, on, rise=0.42):
    """A ribbed collar lying around its opening. `size` = half axes of the opening, narrower towards the front."""
    count, rows = ribs * 6, 9
    a = np.arange(count) / count * 2 * np.pi
    t = np.linspace(0, 1, rows)
    arch = np.sin(np.pi * np.clip(t, 0.0, 1.0)) ** 0.6
    rib = 0.13 * np.cos(ribs * a)
    ring = np.stack([size[0] * np.cos(a) * (1 + 0.12 * np.cos(a)), size[1] * np.sin(a)], -1)
    out = ring / np.linalg.norm(ring, axis=1, keepdims=True)
    grid = np.empty((rows, count, 3))
    grid[..., :2] = centre + ring[None] + out[None] * (t * width)[:, None, None]
    probe = grid.reshape(-1, 3).copy()
    probe[:, 2] = 20.0
    ground = sl.cast([on], probe, (0, 0, -1.0))[0][:, 2].reshape(rows, count)
    ground = sl.lerp(ground[-1][None], ground, 0.35)
    grid[..., 2] = ground + arch[:, None] * (rise + rib[None]) - 0.12
    obj = sl.make_mesh("Neck", grid.reshape(-1, 3), sl.grid_faces(rows, count, wrap_v=True), slot, color)
    sl.recalc_up(obj)
    v, u = np.meshgrid(a * (size[0] + size[1]) / 2, t * width, indexing="xy")
    return sl.set_uv(obj, np.stack([v, u], -1).reshape(-1, 2))


def opening(centre, size, depth):
    """Shape of the hole of a collar, for `fold`."""
    def shape(x, y):
        e = np.hypot((x - centre[0]) / size[0], (y - centre[1]) / size[1])
        return -depth * sl.smoothstep(1.25, 0.75, e)
    return shape


def hanging(name, path, wide, thick, slots, pick, seed=1, ruck=0.22, ribs=None):
    """A sleeve or a sock that lies flat over the front of the drawer and hangs down outside. `wide(t)` and
    `thick(t)` are half sizes, `ribs(t)` the depth of ribs along it."""
    n, m = len(path), 40
    t = np.linspace(0, 1, n)
    run = np.gradient(path, axis=0)
    run /= np.linalg.norm(run, axis=1, keepdims=True)
    out = np.stack([run[:, 2], 0 * t, -run[:, 0]], -1)
    out /= np.linalg.norm(out, axis=1, keepdims=True)
    side = np.cross(out, run)
    a = np.arange(m) / m * 2 * np.pi
    c, s = np.cos(a), np.sin(a)
    c, s = np.sign(c) * np.abs(c) ** 0.8, np.sign(s) * np.abs(s) ** 0.8
    w, h = np.array([wide(k) for k in t]), np.array([thick(k) for k in t])
    loops = path[:, None] + side[:, None] * (w[:, None] * c[None])[..., None]
    lie = h[:, None] * s[None]
    if ribs:
        lie = lie + np.array([ribs(k) for k in t])[:, None] * np.sign(s)[None] * np.cos(c * 26.0)[None]
    loops = loops + out[:, None] * lie[..., None]
    wrinkle = sl.fbm(loops / [2.6, 2.6, 2.0] + seed, 3, seed=seed) * ruck * (np.abs(s) > 0.3)[None]
    wrinkle = wrinkle * np.array([1.0 - 0.8 * (ribs(k) > 0) if ribs else 1.0 for k in t])[:, None] * (s > 0)[None]
    loops = loops + out[:, None] * wrinkle[..., None]
    verts, faces = sl.skin(loops, True, True)
    index = np.array([pick(min(int(f[0]) // m, n - 2) / (n - 1)) for f in faces])
    obj = sl.recalc(sl.make_mesh(name, verts, faces, face_slots=(slots, index)))
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
    uv = np.stack([np.tile(np.concatenate([np.arange(m // 2), np.arange(m // 2)[::-1]]) / (m / 2) * 2 * w.max(), n), np.repeat(along, m)], -1)
    return sl.set_uv(obj, np.vstack([uv, uv[: len(verts) - len(uv)]]))


def over_the_front(x, y, drop, bend=0.0, start=3.2):
    """The way from inside the drawer, up over its front board and down outside."""
    edge = x - FRONT_BOARD
    way = [(x + 3.2, y, 1.6), (x + 1.1, y, start - 0.5), (x - 0.1, y, 4.1), (x - 1.0, y, 4.42), (edge - 0.35, y, 4.15), (edge - 0.85, y, 2.9), (edge - 0.9, y, 0.4)]
    way += [(edge - 0.95 - 0.25 * k, y + bend * k**2, 0.4 - drop * k) for k in (0.35, 0.7, 1.0)]
    return sl.resample(sl.spline(way, 160), 64)


def label(at, size, on, color, thread, turn=0.0):
    """A small sewn label, lying on the cloth."""
    outline = sl.rounded_rect(size[0], size[1], 0.18, count=48)[:, :2]
    piece = sl.flat_shape("Label", outline, 0.1, "ColorLeather", color, edge=0.5)
    c, s = math.cos(turn), math.sin(turn)
    parts = [sl.project(piece, [on], (*at, TOP), (c, s, 0), (-s, c, 0), 0.05)]
    inset = sl.rounded_rect(size[0] - 0.2, size[1] - 0.2, 0.12, count=60)[:, :2]
    inset = np.vstack([inset, inset[:1]]) @ np.array([[c, s], [-s, c]])
    p, n = sl.cast(parts, np.column_stack([inset + at, np.full(len(inset), 20.0)]), (0, 0, -1.0))
    return parts + [fw.stitch_line("Stitch", p + n * 0.02, n, thread, 0.26, 0.16, 0.05)]


def seam(points, on, color, length=0.36, gap=0.2):
    """Stitches along a line on the cloth below."""
    points = sl.resample(np.asarray(points, float), 60)
    p, n = sl.cast([on], np.column_stack([points, np.full(len(points), 20.0)]), (0, 0, -1.0))
    return fw.stitch_line("Stitch", p + n * 0.02, n, color, length, gap, 0.075)


def box(half_x, half_y, top):
    x, y = half_x, half_y
    corners = [(i * x, j * y, k) for i in (-1, 1) for j in (-1, 1) for k in (0.0, top)]
    sl.solid("Fill", np.array(corners), None, "Fabric", exact=False)


def finish(name, parts, shots):
    obj = tk.join("Clothes", parts)
    sl.report([obj], name)
    tk.shade(obj, 60)
    tk.export("soft/" + name)
    if tk.wants_preview():
        for k, (eye, target, fov) in enumerate(shots):
            sl.shoot(f"{name}_{k}", eye, target, fov)


def drawer_fill_a():
    """The deep drawer: a chunky jumper with a sleeve over the front, and a striped T-shirt."""
    sl.start()
    half_x = 18.0
    at, size = np.array([0.0, -11.2]), (half_x, 14.0)
    hole, hole_size = (9.4, 0.0), (3.1, 4.7)
    below = lambda x, y: 0.22 * sl.smoothstep(-0.7, 0.7, np.abs(y) - 7.4) + 0.16 * sl.smoothstep(-0.6, 0.6, -x - 6.0 + 0.4 * y)
    dip = opening(hole, hole_size, 1.0)
    bands = {17: 1, 18: 1, 21: 2, 22: 2, 23: 2, 26: 1, 27: 1}
    jumper = fold("Jumper", at, size, [("Knit", RED), ("Knit", CREAM), ("Knit", MUSTARD)], lambda i, j: bands.get(i, 0), seed=3, ruck=0.3,
                  shape=lambda x, y: below(x, y) + dip(x, y), layer=1.2, bend=2.4)
    parts = [jumper, neck(at + hole, hole_size, 1.9, RED, "Knit", 44, jumper)]
    parts += label(at + np.array([hole[0] + 2.2, 0.0]), (0.55, 1.2), jumper, CREAM, NAVY)
    cuff = lambda t: 1.0 if t > 0.86 else 0.0
    # One sleeve is folded across the chest, sunk into it so that it is no kerb.
    way = np.column_stack([sl.resample(sl.spline([(13.8, -20.4, 0), (8.0, -19.6, 0), (0.0, -17.0, 0), (-8.6, -12.4, 0)], 80), 56)[:, :2], np.full(56, 20.0)])
    way = sl.cast([jumper], way, (0, 0, -1.0))[0]
    way[:, 2] = np.convolve(np.pad(way[:, 2], 4, mode="edge"), np.ones(9) / 9, mode="valid") - 0.12
    parts.append(hanging("Sleeve", way, lambda t: 4.5 - 0.9 * t - 0.3 * cuff(t), lambda t: 0.44, [("Knit", RED), ("Knit", CREAM), ("Knit", MUSTARD)],
                         lambda t: 1 if 0.52 < t < 0.57 or 0.66 < t < 0.71 else 2 if 0.57 <= t <= 0.66 else 0, seed=6, ribs=lambda t: 0.09 * cuff(t)))
    sleeve = over_the_front(-half_x, at[1] - 1.5, 10.5, bend=1.6)
    parts.append(hanging("Sleeve", sleeve, lambda t: 4.3 - 0.7 * t - 0.35 * cuff(t), lambda t: 0.5 + 0.12 * cuff(t), [("Knit", RED), ("Knit", CREAM)],
                         lambda t: 1 if 0.62 < t < 0.68 or 0.72 < t < 0.78 else 0, seed=5, ribs=lambda t: 0.09 * cuff(t)))
    at, size = np.array([0.0, 13.6]), (half_x, 11.6)
    hole, hole_size = (10.6, 0.0), (2.6, 4.2)
    dip = opening(hole, hole_size, 0.8)
    below = lambda x, y: 0.15 * sl.smoothstep(-0.5, 0.5, np.abs(y + 0.3) - 5.9)
    shirt = fold("Shirt", at, size, [("BedSheet", CREAM), ("BedSheet", "#33588a")], lambda i, j: 1 if (i // 2) % 3 == 0 and 13 < i < 56 else 0, seed=8, ruck=0.3,
                 shape=lambda x, y: below(x, y) + dip(x, y), layer=0.6, bend=2.2, top=TOP - 0.1)
    parts += [shirt, neck(at + hole, hole_size, 0.95, "#33588a", "BedSheet", 60, shirt, 0.26)]
    parts += label(at + np.array([hole[0] + 1.75, 0.0]), (0.45, 0.8), shirt, "#fffaf0", RED)
    star = sl.flat_shape("Star", sl.star(5, 2.3, 1.05, 8), 0.12, "Canvas", MUSTARD, edge=0.5)
    parts.append(sl.project(star, [shirt], (0.6, at[1] + 4.6, TOP), (0, -1, 0), (1, 0, 0), 0.05))
    box(half_x, WIDE, TOP)
    finish("drawer_fill_a", parts, [((-50, -34, 34), (0, 0, 1), 42), ((-20, -14, 7.5), (8, -9, 3.4), 60), ((-46, -20, 2), (-18, -10, -2), 38)])


def drawer_fill_b():
    """The shallow drawers: T-shirts filed side by side, folded jeans, and a sock that nobody missed."""
    sl.start()
    half_x = 13.0
    rng = np.random.default_rng(12)
    colors = ["#cf5a40", CREAM, "#3c6d9c", MUSTARD, "#6d9468", "#93506b", "#ece6da", "#3b4a63", "#de8a4e", "#7fa9b8", "#b9473a"]
    striped = {1: "#33588a", 4: CREAM, 7: "#d9b35c", 10: CREAM}
    pitch = 30.6 / len(colors)
    parts = []
    for k, color in enumerate(colors):
        middle = -WIDE + pitch * (k + 0.5)
        double = 0.45 if k % 3 == 1 else 0.0
        slots = [("BedSheet", color), ("BedSheet", striped.get(k, color))]
        parts.append(fold("Shirt", (rng.uniform(-0.25, 0.1), middle), (half_x - rng.uniform(0.0, 0.5), pitch / 2 + 0.5), slots,
                          lambda i, j, stripes=k in striped: 1 if stripes and i > 13 and (i // 2) % 2 == 0 else 0, bend=1.5, top=TOP + 0.1 - rng.uniform(0, 0.35), step=0.9, fine=8,
                          seed=20 + k, ruck=0.22, shape=lambda x, y, d=double: -d * np.exp(-((y / 0.24) ** 2)), layer=0.5))
    at, size = np.array([0.0, 15.2]), (half_x, 9.95)
    jeans = fold("Jeans", at, size, [("Denim", None)], seed=41, ruck=0.32, layer=1.1, shape=lambda x, y: 0.2 * sl.smoothstep(-0.25, 0.25, x - 7.6) - 0.22 * np.exp(-(((y - 0.4) / 0.35) ** 2)) * sl.smoothstep(7.4, 6.6, x))
    parts.append(jeans)
    amber = "#d99a3c"
    for x in (7.95, 10.9):
        parts.append(seam([(x, at[1] - 8.6), (x, at[1] + 8.6)], jeans, amber))
    # A back pocket with a star, sewn on with two lines.
    outline = np.array([(-3.5, 3.6), (-3.3, -2.6), (0.0, -4.4), (3.3, -2.6), (3.5, 3.6)])
    dense = sl.resample(np.vstack([outline, outline[:1]]), 90)[:-1]
    middle = np.array([1.6, at[1] - 4.5])
    pocket = sl.project(sl.flat_shape("Pocket", dense, 0.2, "Denim", "#e9eefc", edge=0.55), [jeans], (*middle, TOP), (0, -1, 0), (1, 0, 0), 0.09)
    parts.append(pocket)
    for inset in (0.9, 0.78):
        line = np.array([(middle[0] + q * inset - (0.0 if inset > 0.8 else 0.12), middle[1] - p * inset) for p, q in outline])
        parts.append(seam(line, pocket, amber, 0.3, 0.17))
    parts.append(seam([(middle[0] + 2.7, middle[1] - 3.2), (middle[0] + 2.7, middle[1] + 3.2)], pocket, amber))
    patch = sl.flat_shape("Star", sl.star(5, 1.3, 0.6, 5), 0.12, "Canvas", MUSTARD, edge=0.4)
    parts.append(sl.project(patch, [pocket], (*middle, TOP), (0, -1, 0), (1, 0, 0), 0.05))
    parts += label((9.4, at[1] - 4.6), (1.15, 1.9), jeans, "#a9713c", CREAM)
    for y in (at[1] + 0.4, at[1] - 7.9):
        loop = sl.spline([(7.3, y, TOP + 0.1), (8.3, y, TOP + 0.5), (10.2, y, TOP + 0.55), (11.5, y, TOP + 0.1)], 14)
        parts.append(sl.ribbon_object("Loop", loop, (0, 1, 0), 0.75, 0.16, "Denim", "#dfe6f8"))
    leg = lambda t: 2.5 + 0.5 * math.exp(-(((t - 0.72) / 0.09) ** 2)) - 0.15 * t
    sock = over_the_front(-half_x, at[1] + 1.6, 9.5, bend=-3.4)
    parts.append(hanging("Sock", sock, lambda t: leg(t) * math.sqrt(max(1 - max(0.0, (t - 0.9) / 0.1) ** 2, 0.02)), lambda t: 0.42 * math.sqrt(max(1 - max(0.0, (t - 0.9) / 0.1) ** 2, 0.1)),
                         [("Knit", "#3f8f8a"), ("Knit", CREAM), ("Knit", "#e58a3c")], lambda t: 2 if t > 0.88 or 0.66 < t < 0.76 else (1 if int(t * 22) % 2 else 0), seed=9))
    box(half_x, WIDE, TOP)
    finish("drawer_fill_b", parts, [((-44, -34, 32), (0, 0, 1), 42), ((-15, -20, 7.5), (6, 6, 3.4), 60), ((-40, 20, 3), (-13, 15, -1.5), 34)])


def drawer_spill():
    """A pyjama leg across the gap between two drawers, so that cars get over it."""
    sl.start()
    half = (13.4, 5.6)
    stripes = lambda i, j: 1 if (j // 2) % 3 == 0 else 0
    leg = fold("Leg", (0, 0), half, [("BedSheet", "#8fb39a"), ("BedSheet", CREAM)], stripes, bend=1.5, top=1.0, step=0.55, seed=60, ruck=0.3, layer=0.5,
               shape=lambda x, y: -0.35 * np.exp(-((y / 1.9) ** 2)) + 0.12 * np.sin(1.1 * y + 0.35 * x))
    parts = [leg, seam([(-11.6, -5.0), (-11.6, 5.0)], leg, RED)]
    sl.top_solid([leg], "Fabric", 0.8, 1, soft_edge=1.6)
    finish("drawer_spill", parts, [((-24, -16, 15), (0, 0, 0), 40)])


ITEMS = {f.__name__: f for f in (drawer_fill_a, drawer_fill_b, drawer_spill)}


def main():
    wanted = [a for a in sys.argv if a in ITEMS]
    for name in wanted or ITEMS:
        ITEMS[name]()


if __name__ == "__main__":
    main()
