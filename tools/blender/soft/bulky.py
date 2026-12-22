# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The big soft things: a backpack that leans, a bean bag, a basket full of laundry.

`tools/game model soft/bulky --preview [-- name]`
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import clothsim as cs  # noqa: E402
import footwear as fw  # noqa: E402
import sewing  # noqa: E402
import softlib as sl  # noqa: E402

tk = sl.tk


def finish(name, parts, shots, angle=60):
    obj = tk.join("Thing", parts)
    sl.report([obj], name)
    tk.shade(obj, angle)
    tk.export("soft/" + name)
    if tk.wants_preview():
        for k, (eye, target, fov) in enumerate(shots):
            sl.shoot(f"{name}_{k}", eye, target, fov)


def signed_power(x, p):
    return np.sign(x) * np.abs(x) ** p


def bag(name, half, at, color, slot="Nylon", power=4.5, size=(44, 30), seed=1, folds=0.35, belly=0.0, sag=0.0, shape=None):
    """A stuffed box with soft edges and wrinkles: `half` sizes, middle of the bottom at `at`."""
    nu, nv = size
    lon = np.linspace(0, 2 * np.pi, nu, endpoint=False)
    lat = np.linspace(-np.pi / 2, np.pi / 2, nv)
    e = 2 / power
    unit = np.stack([
        signed_power(np.cos(lat), e)[:, None] * signed_power(np.cos(lon), e), signed_power(np.cos(lat), e)[:, None] * signed_power(np.sin(lon), e),
        np.repeat(signed_power(np.sin(lat), e)[:, None], nu, 1),
    ], -1)
    v = unit * np.asarray(half, float)
    if shape:
        v = shape(unit, v)
    faces = sl.grid_faces(nv, nu, wrap_v=True)
    n = sl.vertex_normals(v.reshape(-1, 3), faces).reshape(v.shape)
    if (n * v).sum() < 0:
        n, faces = -n, faces[:, ::-1]
    n[0], n[-1] = [0, 0, -1], [0, 0, 1]
    low = 0.5 - 0.5 * unit[..., 2]
    wrinkle = folds * (sl.ridged(v / [7.0, 7.0, 4.0] + seed, 2, seed=seed) - 0.45) + 0.5 * folds * sl.fbm(v / 3.4, 2, seed=seed + 4)
    v = v + n * (wrinkle + belly * np.exp(-(((low - 0.72) / 0.22) ** 2)))[..., None]
    v[..., 2] -= sag * low * (1 - unit[..., 0] ** 2) * (1 - unit[..., 1] ** 2)
    v[..., 2] = np.maximum(v[..., 2], -half[2] + 0.02)
    obj = sl.make_mesh(name, (v + [0, 0, half[2]]).reshape(-1, 3) + np.asarray(at, float), faces, slot, color)
    sl.weld(obj, 1e-3)
    tk.uv_cm(obj)
    return obj


def zip_on(target, points, inwards, tape, count=90, lift=0.0):
    """A zip along a line, pressed on a bag. Returns its parts and the end for the pull."""
    line = sl.spline(np.asarray(points, float), count)
    p, n = sl.cast(target, line, inwards)
    for _ in range(3):
        p[1:-1] = 0.5 * p[1:-1] + 0.25 * (p[2:] + p[:-2])
        n[1:-1] = 0.5 * n[1:-1] + 0.25 * (n[2:] + n[:-2])
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    return sewing.zipper(p + n * lift, n, tape), (p[-1] + n[-1] * lift, n[-1])


def pull(at, out, cord, down=(0, 0, -1.0), length=4.4):
    """The runner of a zip with a loop of cord."""
    at, out, down = (np.asarray(v, float) for v in (at, out, down))
    side = np.cross(out, down)
    runner = tk.box("Runner", (1.3, 0.55, 1.7), (0, 0, 0), "BrushedSteel", bevel=0.14)
    frame = np.stack([side / np.linalg.norm(side), out, np.cross(side / np.linalg.norm(side), out)])
    sl.set_vertices(runner, sl.vertices(runner) @ frame + at + out * 0.55)
    tk.uv_cm(runner)
    a = at + out * 0.85
    loop = sl.spline([a, a + down * length * 0.5 + side * 0.28 + out * 0.2, a + down * length + out * 0.1, a + down * length * 0.5 - side * 0.28 + out * 0.2, a], 22)
    return [runner, sl.tube_object("Cord", loop, 0.17, 6, "Canvas", cord)]


def backpack():
    sl.start()
    teal, dark, amber, cream = "#2f6f66", "#1f3a3d", "#f0a93a", "#efe7d3"

    def dome(u, v):
        # Rounder on top, straight at the back.
        v = v.copy()
        up = sl.smoothstep(0.15, 1.0, u[..., 2])
        v[..., 0] *= 1 - 0.16 * up**1.5
        v[..., 1] = np.where(v[..., 1] < 0, v[..., 1] * (1 - 0.20 * up), v[..., 1] * 0.86)
        return v

    main_ = bag("Main", (14.8, 8.4, 20.2), (0, 1.0, 0.0), teal, power=3.9, size=(60, 44), seed=2, folds=0.55, belly=0.8, sag=0.0, shape=dome)
    front = bag("Front", (11.6, 4.4, 9.6), (0, -7.0, 1.6), teal, power=4.4, size=(48, 30), seed=6, folds=0.5, belly=0.5)
    lid = bag("Lid", (9.4, 2.7, 4.6), (0, -7.0, 24.0), dark, power=3.6, size=(40, 22), seed=9, folds=0.3)
    parts = [main_, front, lid]
    y = (0.0, 1.0, 0.0)
    # Bottom of strong cloth, piping around the main bag.
    base = bag("Base", (15.0, 8.7, 4.4), (0, 1.0, 0.0), dark, slot="Canvas", power=4.4, size=(56, 18), seed=12, folds=0.2, belly=0.6)
    parts.append(base)
    # Zips: around the main compartment, over the front pocket and the lid.
    arc = [(-14.0, -30, 15.0), (-13.2, -30, 27.0), (-9.6, -30, 35.4), (0.0, -30, 37.8), (9.6, -30, 35.4), (13.2, -30, 27.0), (14.0, -30, 15.0)]
    made, (at, out) = zip_on(main_, arc, y, dark, 130)
    parts += made + pull(at, out, amber)
    made, (at, out) = zip_on(front, [(-10.0, -30, 11.8), (-8.0, -30, 17.2), (0.0, -30, 18.6), (8.0, -30, 17.2), (10.0, -30, 11.8)], y, dark, 80)
    parts += made + pull(at, out, amber)
    made, (at, out) = zip_on(lid, [(-7.8, -30, 29.8), (0.0, -30, 30.6), (7.8, -30, 29.8)], y, "#152628", 50)
    parts += made + pull(at, out, amber, length=3.4)
    # A reflecting band across the front pocket, and the badge.
    across, up = np.meshgrid(np.linspace(-11.2, 11.2, 45), np.linspace(-0.85, 0.85, 5), indexing="ij")
    v, f, _ = sl.thicken(np.stack([across, up, 0 * up], -1).reshape(-1, 3), sl.grid_faces(45, 5), 0.16, 0.0)
    band = sl.make_mesh("Reflector", v, f, "Nylon", "#dfe6ea")
    tk.uv_cm(band)
    parts.append(sl.project(band, [front, base], (0.0, -30, 6.6), (1, 0, 0), (0, 0, 1), 0.06))
    badge = sl.flat_shape("Badge", sl.disc(3.0, 34), 0.24, "Canvas", cream, edge=0.9)
    parts.append(sl.project(badge, front, (4.4, -30, 11.4), (1, 0, 0), (0, 0, 1), 0.02))
    planet = sl.flat_shape("Planet", sl.disc(1.35, 24), 0.2, "Canvas", "#c8433c", edge=0.7)
    parts.append(sl.project(planet, [front, badge], (4.4, -30, 11.4), (1, 0, 0), (0, 0, 1), 0.02))
    t = np.linspace(0, 2 * np.pi, 48, endpoint=False)
    outer = np.stack([2.5 * np.cos(t), 0.78 * np.sin(t)], -1)
    ring = sl.flat_shape("Orbit", outer, 0.16, "Canvas", dark, holes=[(outer * [0.82, 0.5])[::-1]], edge=0.7)
    parts.append(sl.project(ring, [front, badge, planet], (4.4, -30, 11.4), (1, 0, 0.35), (-0.35, 0, 1), 0.02))
    circle = np.stack([4.4 + 2.62 * np.cos(np.append(t, 0)), np.full(49, -30.0), 11.4 + 2.62 * np.sin(np.append(t, 0))], -1)
    p, n = sl.cast([front, badge], circle, y)
    parts.append(fw.stitch_line("BadgeStitch", p + n * 0.02, n, "#c8433c", length=0.45, gap=0.28, thick=0.1))
    # Side pockets of net cloth with an elastic edge, one with a bottle's worth of bulge.
    for side in (-1, 1):
        pocket = bag("Side", (3.2, 6.0, 7.2), (side * 14.4, 1.0, 1.0), dark, slot="Canvas", power=3.4, size=(34, 22), seed=20 + side, folds=0.4, belly=0.3)
        v = sl.vertices(pocket)
        v[:, 2] = np.minimum(v[:, 2], 13.6 + 0.25 * np.sin(v[:, 1] * 2.2))
        sl.set_vertices(pocket, v)
        tk.uv_cm(pocket)
        parts.append(pocket)
        a = np.linspace(-0.5 * np.pi, 0.5 * np.pi, 26)
        rim = np.stack([side * (14.4 + 3.0 * np.cos(a)), 1.0 + 5.7 * np.sin(a), 13.7 + 0.2 * np.sin(a * 7)], -1)
        parts.append(sl.tube_object("Elastic", rim, 0.42, 8, "Knit", amber))
    # Compression straps with buckles over the front.
    for side in (-1, 1):
        strap = np.stack([np.linspace(side * 15.6, side * 10.6, 16), np.linspace(-1.0, -30.0, 16), np.full(16, 21.4)], -1)
        way = np.stack([np.linspace(-side * 1.0, -side * 0.1, 16), np.linspace(0.05, 1.0, 16), np.zeros(16)], -1)
        start = strap - way * 12
        p, n = sl.cast([main_], start * [1, 0.45, 1], way)
        parts.append(sl.ribbon_object("Strap", sl.spline(p[::3] + n[::3] * 0.2, 24), (0, 0, 1.0), 2.1, 0.24, "Canvas", dark))
    # Carrying handle and shoulder straps at the back (+Y), hanging to the floor.
    handle = sl.spline([(-3.6, 4.6, 39.2), (-3.4, 4.9, 41.4), (0, 5.2, 42.7), (3.4, 4.9, 41.4), (3.6, 4.6, 39.2)], 24)
    parts.append(sl.ribbon_object("Handle", handle, (0, 1.0, 0.1), 2.2, 0.7, "Canvas", dark))
    for side in (-1, 1):
        pad = sl.spline([(side * 4.4, 7.4, 37.4), (side * 6.6, 10.6, 32.0), (side * 8.2, 11.6, 23.0), (side * 9.8, 11.0, 14.0), (side * 11.6, 9.8, 8.6)], 34)
        parts.append(sl.ribbon_object("Pad", pad, (1.0, 0.05, 0.12), 6.0, 1.3, "Nylon", teal))
        parts.append(sl.ribbon_object("PadEdge", pad + [0, 0.1, 0], (1.0, 0.05, 0.12), 6.7, 0.5, "Canvas", dark))
        web = sl.spline([(side * 11.6, 9.9, 8.8), (side * 13.4, 9.2, 5.2), (side * 14.4, 6.6, 3.0)], 16)
        parts.append(sl.ribbon_object("Web", web, (0.2, 0.9, 0.3), 2.2, 0.24, "Canvas", dark))
        loose = sl.spline([(side * 12.0, 10.4, 8.0), (side * 13.8, 12.0, 4.0), (side * 15.4, 12.8, 0.9), (side * 17.4, 11.6, 0.25), (side * 19.0, 9.0, 0.22)], 24)
        parts.append(sl.ribbon_object("WebEnd", loose, (0.3, 0.9, 0.0), 2.2, 0.22, "Canvas", dark))
        buckle = tk.box("Buckle", (3.0, 0.7, 2.4), (side * 11.8, 10.3, 8.6), "ColorPlastic", "#14181b", bevel=0.22)
        tk.uv_cm(buckle)
        parts.append(buckle)
    # A felt star on a string hangs from the big zip.
    star = sl.flat_shape("Star", sl.star(5, 1.9, 0.95), 0.6, "Plush", amber, edge=0.8)
    v = sl.vertices(star)
    front_y = sl.cast(main_, [(14.0, -30, 9.4)], y)[0][0][1]
    sl.set_vertices(star, np.stack([v[:, 0] + 13.2, front_y - 1.2 - v[:, 2], v[:, 1] + 8.0], -1))
    parts.append(sl.recalc(star))
    # Lean it back against whatever stands behind it.
    webs = [o for o in parts if o.name.startswith(("WebEnd",))]
    lean = [o for o in parts if o not in webs]
    slope = math.tan(math.radians(14.0))
    for o in lean:
        v = sl.vertices(o)
        # The bottom stays flat on the floor, the rest bends back over it and sinks in a little.
        v[:, 1] += slope * np.where(v[:, 2] < 10.0, np.maximum(v[:, 2], 0.0) ** 2 / 20.0, v[:, 2] - 5.0)
        v[:, 2] -= 0.030 * np.maximum(v[:, 2] - 3.0, 0.0)
        sl.set_vertices(o, v)
    shift = [0.0, -2.0, 0.0]
    for o in parts:
        sl.move(o, shift)
    sl.hull_of(main_, "Fabric", "main")
    sl.hull_of(front, "Fabric", "front")
    finish("backpack", parts, [((44, -72, 26), (0, 0, 19), 38), ((-12, -48, 8), (0, 0, 15), 46), ((-50, 60, 24), (0, 0, 18), 38)])


def around_axis(marks, rows, a):
    """A profile of (radius, height) turned around the vertical axis: grid of points and the lengths along it."""
    line = sl.resample(sl.spline(np.asarray(marks, float), 300), rows)
    r, z = line[:, 0], np.maximum(line[:, 1], 0.05)
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    return np.stack([r[:, None] * np.cos(a), r[:, None] * np.sin(a), np.repeat(z[:, None], len(a), 1)], -1), along


def bean_bag():
    """A sack that is too big for its beans. The cloth settles on them in a simulation, so it creases like a real one."""
    sl.start()
    teal, light, dark = "#35827a", "#e9dfc8", "#1f4f4b"
    around, rows, panels = 144, 46, 6
    a = np.arange(around) / around * 2 * np.pi
    sack, along = around_axis([(28.0, 0.3), (32.6, 1.6), (34.2, 6.2), (33.4, 12.2), (29.8, 18.0), (23.4, 23.0), (15.0, 26.8), (7.0, 28.8), (1.6, 29.4)], rows, a)
    # Somebody just got up: the beans have a hollow on top, open towards -Y.
    beans, _ = around_axis([(28.4, 0.1), (31.0, 1.6), (31.8, 6.0), (30.4, 11.2), (26.2, 15.8), (19.4, 19.6), (10.0, 21.8), (0.3, 22.4)], 30, a[::3])
    hollow = np.hypot(beans[..., 0] / 15.0, (beans[..., 1] + 6.0) / 13.5)
    beans[..., 2] -= 6.6 * np.exp(-(hollow**2) * 1.2) * sl.smoothstep(6.0, 18.0, beans[..., 2])
    away = beans * [1, 1, 0.6] - [0, 0, 5.0]
    away /= np.linalg.norm(away, axis=-1, keepdims=True)
    beans += away * (1.3 * sl.fbm(beans / 11.0, 2, seed=3) * sl.smoothstep(1.0, 6.0, beans[..., 2]))[..., None]
    sim = cs.ClothSim(0.02)
    sim.floor(0.0, gap=0.2, friction=30.0)
    v, f = sl.skin(beans, first_cap=True, last_cap=True)
    sim.collider("Beans", v, f, gap=0.45, friction=8.0)
    pins = np.zeros(rows * around)
    pins[:around] = 1.0
    start = sack * [0.985, 0.985, 1.0] + sl.fbm(sack.reshape(-1, 3) / 6.0, 2, seed=5).reshape(rows, around, 1) * [0.5, 0.5, 0.5] * sl.smoothstep(2.0, 8.0, sack[..., 2])[..., None]
    cloth = sim.cloth("Sack", start.reshape(-1, 3), sl.grid_faces(rows, around, wrap_v=True), rest=sack.reshape(-1, 3), pins=pins, thickness=0.5, self_collision=False, quality=6, collision_quality=2,
                      mass=0.5, tension=30.0, compression=22.0, shear=12.0, bending=2.2, friction=14.0, air=2.0)
    sim.run(60)
    grid = sim.positions(cloth).reshape(rows, around, 3)
    sim.close()

    n = sl.vertex_normals(grid.reshape(-1, 3), sl.grid_faces(rows, around, wrap_v=True)).reshape(grid.shape)
    n *= np.sign((n * (grid - [0, 0, 8.0])).sum())
    panel = (a / (2 * np.pi) * panels) % 1.0
    off = np.minimum(panel, 1 - panel)[None] * np.hypot(grid[..., 0], grid[..., 1]) * 2 * np.pi / panels
    # Six panels: sunk seams whose thread draws the cloth together.
    seam = -0.5 * np.exp(-((off / 1.0) ** 2)) + 0.16 * np.exp(-((off / 2.6) ** 2)) * np.cos(along[:, None] * 2.4)
    grid += n * ((seam + 0.10 * sl.fbm(grid / 2.6, 2, seed=5)) * sl.smoothstep(1.0, 4.0, grid[..., 2]))[..., None]
    grid[..., 2] = np.maximum(grid[..., 2], 0.05)
    verts, faces = sl.skin(grid, last_cap=True, first_cap=True)
    share = along / along[-1]
    row, column = np.divmod(np.arange(len(faces)), around)
    ring = share[np.minimum(row, rows - 1)]
    slots = np.where((row >= rows - 1) | (ring > 0.93) | (ring < 0.17), 1, np.where((column // (around // panels)) % 3 == 1, 2, 0))
    body = sl.recalc(sl.make_mesh("Bag", verts, faces, face_slots=([("Canvas", teal), ("Canvas", dark), ("Canvas", light)], slots)))
    tk.uv_cm(body)
    parts = [body]
    # Piping in the seams and a loop to carry it.
    first, last = 1, int(np.argmax(share > 0.95))
    for k in range(panels):
        column = k * (around // panels)
        line = sl.resample(grid[first:last, column] + n[first:last, column] * 0.1, 64)
        line[:, 2] = np.maximum(line[:, 2], 0.4)
        parts.append(sl.tube_object("Piping", line, 0.38, 7, "Canvas", dark))
    for edge in (0.93, 0.17):
        k = int(np.argmax(share > edge))
        ring = grid[k] + n[k] * 0.1
        ring[:, 2] = np.maximum(ring[:, 2], 0.4)
        parts.append(sl.tube_object("Piping", ring, 0.38, 7, "Canvas", dark, closed=True))
    top = grid[-1].mean(axis=0)
    ends, _ = sl.cast(body, top + np.array([[-4.6, 3.0, 20.0], [4.6, 3.0, 20.0]]), (0, 0, -1.0))
    handle = sl.spline([ends[0] - [0, 0, 0.3], ends[0] + [0.8, 0.2, 2.6], (ends[0] + ends[1]) / 2 + [0, 0.8, 5.0], ends[1] + [-0.8, 0.2, 2.6], ends[1] - [0, 0, 0.3]], 26)
    parts.append(sl.ribbon_object("Handle", handle, (0, 1.0, 0.0), 3.4, 0.45, "Canvas", dark))
    label = sl.flat_shape("Label", np.array([(-2.6, -1.6), (2.6, -1.6), (2.6, 1.6), (-2.6, 1.6)]), 0.16, "ColorLeather", "#8a5a34", edge=0.9)
    at = (6.0, -60.0, 8.4)
    parts.append(sl.project(label, body, at, (1, 0, 0), (0, 0, 1), 0.1))
    mark = sl.flat_shape("Mark", sl.star(5, 1.15, 0.55), 0.12, "Canvas", light, edge=0.5)
    parts.append(sl.project(mark, [body, label], at, (1, 0, 0), (0, 0, 1), 0.02))
    sl.top_solid([body], "Fabric", 2.0, 3)
    finish("bean_bag", parts, [((54, -78, 34), (0, 0, 9), 40), ((-14, -70, 8), (0, 0, 11), 44)])


# ---------------------------------------------------------------------------------------------


def laundry_basket():
    sl.start()
    white, blue = "#e6ecef", "#6f9fc4"
    height, top_half, low_half, count = 28.0, (22.4, 16.4), (18.6, 12.8), 176

    def ring(z, out=0.0):
        t = z / height
        hx, hy = (low_half[i] + (top_half[i] - low_half[i]) * t for i in (0, 1))
        return sl.rounded_rect(hx + out, hy + out, 5.4 + 1.4 * t, z, count)

    parts = []

    def wall(z0, z1, thick=0.5, color=white):
        """A closed band of plastic between two heights."""
        loops = [ring(z0, -thick / 2), ring(z0 + 0.08, thick / 2 - 0.05), ring(z0 + 0.2, thick / 2), ring(z1 - 0.2, thick / 2), ring(z1 - 0.08, thick / 2 - 0.05), ring(z1, -thick / 2)]
        verts, faces = sl.skin(np.array(loops), wrap=True)
        obj = sl.recalc(sl.make_mesh("Band", verts, faces, "ColorPlastic", color))
        tk.uv_cm(obj)
        parts.append(obj)

    wall(0.0, 5.4)
    wall(14.4, 16.4)
    wall(24.6, 28.0)
    floor = np.array([ring(0.0, -0.4), ring(0.0, -4.0)])
    verts, faces = sl.skin(floor[::-1], first_cap=True)
    plate = sl.make_mesh("Floor", verts + [0, 0, 0.5], faces, "ColorPlastic", white)
    tk.uv_cm(sl.recalc_up(plate))
    parts.append(plate)
    # Bars between the bands: the slots let the light and the laundry show.
    bars = 44
    for z0, z1 in ((5.2, 14.6), (16.2, 24.8)):
        low, high = ring(z0), ring(z1)
        for k in range(bars):
            i, j = int(k * count / bars), int(k * count / bars) + 2
            quad = []
            for line, z in ((low, z0), (high, z1)):
                middle = line.mean(axis=0)
                for index, inset in ((i, 0.24), (j, 0.24), (j, -0.24), (i, -0.24)):
                    q = line[index % count]
                    away = q - middle
                    quad.append(q + away / np.linalg.norm(away) * inset)
            quad = np.array(quad)
            bar = sl.make_mesh("Bar", quad, [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], "ColorPlastic", white, smooth=False)
            parts.append(sl.recalc(bar))
    tk.uv_cm(parts[-1])
    # Rolled rim with two handles.
    rim = ring(28.0, 0.25)
    parts.append(sl.tube_object("Rim", rim, 0.85, 10, "ColorPlastic", white, closed=True))
    for side in (-1, 1):
        grip = sl.spline([(side * 21.8, -5.6, 28.2), (side * 23.6, -4.8, 29.0), (side * 24.4, 0.0, 29.3), (side * 23.6, 4.8, 29.0), (side * 21.8, 5.6, 28.2)], 30)
        parts.append(sl.tube_object("Grip", grip, 1.0, 12, "ColorPlastic", blue, flat=0.2))
    hull = np.vstack([ring(0.0, 0.3), ring(28.6, 0.9)])
    sl.solid("Basket", hull[::4], None, "HardPlastic", False, "basket")
    # The laundry: crumpled pieces that fill the basket and look over the rim.
    pieces = [
        ("BedSheet", "#c9d7e6", (-8.0, 2.0), (12.5, 13.0), 29.6, 3), ("Terry", "#d9674f", (9.0, 5.4), (11.4, 9.4), 31.0, 7), ("Denim", None, (7.6, -6.4), (12.0, 8.2), 30.0, 11),
        ("Knit", "#e2b04a", (-9.8, -7.0), (10.4, 7.6), 30.6, 15), ("Canvas", "#4f8a72", (0.0, 0.8), (9.4, 8.4), 32.6, 19),
    ]
    for slot, color, at, half, top, seed in pieces:
        m, rows = 52, 17
        a = np.arange(m) / m * 2 * np.pi
        t = np.linspace(0.0, 1.0, rows)
        r = np.sin(t * np.pi / 2) ** 0.9
        x, y = half[0] * r[:, None] * np.cos(a), half[1] * r[:, None] * np.sin(a)
        z = top - 11.0 * (1 - np.cos(t * np.pi / 2))[:, None] ** 1.2 + 0 * x
        g = np.stack([at[0] + x, at[1] + y, z], -1)
        fold = sl.ridged(np.stack([g[..., 0] / 7.0, g[..., 1] / 5.0, 0 * z + seed], -1), 3, seed=seed)
        g[..., 2] += 3.4 * (fold - 0.45) + 0.6 * sl.fbm(g / 2.4, 2, seed=seed + 1)
        swirl = sl.fbm(np.stack([g[..., 0] / 5.0, g[..., 1] / 5.0, 0 * z + 2.0], -1), 2, seed=seed + 2)
        g[..., 0] += 1.3 * swirl
        # Nothing pokes through the walls.
        limit = np.array([top_half[0] - 1.0, top_half[1] - 1.0]) - np.clip(28.0 - g[..., 2], 0, 20)[..., None] * 0.14
        g[..., 0], g[..., 1] = np.clip(g[..., 0], -limit[..., 0], limit[..., 0]), np.clip(g[..., 1], -limit[..., 1], limit[..., 1])
        g[0] = g[0].mean(axis=0)
        verts, faces = sl.skin(g)
        cloth = sl.make_mesh("Laundry", verts, faces, slot, color)
        sl.recalc_up(sl.weld(cloth, 1e-3))
        tk.uv_cm(cloth)
        parts.append(cloth)
    # A sleeve hangs over the front.
    line = sl.spline([(-6.0, -9.0, 30.4), (-6.6, -14.4, 31.0), (-7.0, -17.8, 29.2), (-7.4, -18.6, 24.0), (-7.0, -18.0, 17.0), (-7.6, -17.4, 11.6)], 46)
    t = np.linspace(0, 1, 46)
    m = 26
    a = np.arange(m) / m * 2 * np.pi
    loops = []
    for k, p in enumerate(line):
        wide = 4.2 - 0.9 * sl.smoothstep(0.55, 0.95, t[k])
        deep = 0.95 + 0.25 * math.sin(k * 0.8 + 1.0)
        tilt = line[min(k + 1, 45)] - line[max(k - 1, 0)]
        tilt /= np.linalg.norm(tilt)
        out = np.cross([1.0, 0, 0], tilt)
        loops.append(p + np.outer(np.cos(a) * wide, [1.0, 0, 0]) + np.outer(np.sin(a) * deep, out))
    loops = np.array(loops)
    lump = 0.62 * (sl.ridged((loops + loops[..., [2, 0, 0]] * [0.5, 0, 0]) / [4.2, 3.0, 2.8], 2, seed=4) - 0.4) + 0.75 * sl.fbm(loops / 4.6, 2, seed=8)
    lump = lump * (1 - 0.7 * sl.smoothstep(0.82, 0.9, t))[:, None]
    middle = loops.mean(axis=1, keepdims=True)
    way = (loops - middle) / np.maximum(np.linalg.norm(loops - middle, axis=-1, keepdims=True), 1e-6)
    loops = loops + way * lump[..., None]
    end = middle[-1] + (loops[-1] - middle[-1]) * 0.85 + [0, 0, 0.8]
    verts, faces = sl.skin(np.concatenate([loops, end[None]]), last_cap=True)
    row = np.minimum(np.arange(len(faces)) // m, 45)
    slots = np.where((row >= 39) & (row <= 41), 1, 0)
    sleeve = sl.recalc(sl.make_mesh("Sleeve", verts, faces, face_slots=([("Knit", "#e2b04a"), ("Knit", "#f3ead2")], slots)))
    tk.uv_cm(sleeve)
    parts.append(sleeve)
    finish("laundry_basket", parts, [((56, -76, 46), (0, 0, 16), 38), ((-14, -58, 9), (0, 0, 16), 46)])


ITEMS = {f.__name__: f for f in (backpack, bean_bag, laundry_basket)}


def main():
    wanted = [a for a in sys.argv if a in ITEMS]
    for name in wanted or ITEMS:
        ITEMS[name]()


if __name__ == "__main__":
    main()
