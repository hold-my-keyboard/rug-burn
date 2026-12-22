# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Clothes that somebody dropped on the floor or over a chair, and cushions.
`tools/game model soft/lying --preview [-- name]`

The cut of a piece of clothing is a flat outline. It is pushed together a little and falls on the floor. Everything
sewn or printed on it is made in the flat cut and follows the cloth (`Dropped.wrap`, `Dropped.stitches`)."""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402
from mathutils import Vector  # noqa: E402
from mathutils.bvhtree import BVHTree  # noqa: E402
from mathutils.geometry import delaunay_2d_cdt  # noqa: E402

import clothsim as cs  # noqa: E402
import cushions  # noqa: E402
import footwear as fw  # noqa: E402
import sewing  # noqa: E402
import softlib as sl  # noqa: E402

tk = sl.tk
CREAM, RED, NAVY, MUSTARD, TEAL = "#f3ead7", "#c04a39", "#2c4366", "#e6ac3c", "#3b8d89"


def mirrored(right):
    """A closed outline from its right half, given from the top middle clockwise to the bottom middle."""
    right = np.asarray(right, float)
    left = right[::-1] * [-1.0, 1.0]
    return np.vstack([right, left[1:-1] if right[0][0] == 0 and right[-1][0] == 0 else left])


def inside(points, outline):
    """Which points are inside a closed outline."""
    a, b = outline, np.roll(outline, -1, axis=0)
    x, y = points[:, 0, None], points[:, 1, None]
    cross = (a[None, :, 1] > y) != (b[None, :, 1] > y)
    with np.errstate(divide="ignore", invalid="ignore"):
        at = a[None, :, 0] + (y - a[None, :, 1]) / (b[None, :, 1] - a[None, :, 1]) * (b[None, :, 0] - a[None, :, 0])
    return (np.sum(cross & (x < at), axis=1) % 2) == 1


def to_outline(points, outline):
    """Distance of points from a closed outline."""
    a, b = outline, np.roll(outline, -1, axis=0)
    ab = b - a
    t = np.clip(((points[:, None] - a[None]) * ab[None]).sum(-1) / np.maximum((ab**2).sum(-1), 1e-9)[None], 0, 1)
    return np.linalg.norm(points[:, None] - (a[None] + t[..., None] * ab[None]), axis=-1).min(axis=1)


class Dropped:
    """A flat piece of cloth on the floor or over something. Made in the order: cut, `fall` or `settle`, body, then
    trimmings."""

    def __init__(self, outline, step=1.3, seed=1, line=None):
        """`line` is where two colours meet: edges of the mesh follow it, so that it does not look torn."""
        length = np.linalg.norm(np.diff(np.vstack([outline, outline[:1]]), axis=0), axis=1).sum()
        self.outline = sl.resample(np.vstack([outline, outline[:1]]), int(length / step) + 1)[:-1, :2]
        lo, hi = self.outline.min(axis=0), self.outline.max(axis=0)
        gx, gy = np.meshgrid(np.arange(lo[0], hi[0], step), np.arange(lo[1], hi[1], step * 0.87), indexing="ij")
        gx = gx + (np.arange(gx.shape[1]) % 2) * step / 2
        grid = np.stack([gx, gy], -1).reshape(-1, 2) + np.random.default_rng(seed).uniform(-0.14, 0.14, (gx.size, 2)) * step
        grid = grid[inside(grid, self.outline)]
        grid = grid[to_outline(grid, self.outline) > 0.55 * step]
        edges, count = [], len(self.outline)
        points = [self.outline]
        if line is not None:
            line = sl.resample(line, int(np.linalg.norm(np.diff(line, axis=0), axis=1).sum() / step) + 2)[:, :2]
            line = line[inside(line, self.outline) & (to_outline(line, self.outline) > 0.02)]
            grid = grid[np.linalg.norm(grid[:, None] - line[None], axis=-1).min(axis=1) > 0.6 * step]
            points.append(line)
            edges = [(count + k, count + k + 1) for k in range(len(line) - 1)]
        points = np.vstack([*points, grid])
        verts, _, faces, *_ = delaunay_2d_cdt([Vector(p) for p in points], edges, [list(range(count))], 1, 1e-5)
        self.flat = np.array([[*v, 0.0] for v in verts])
        self.faces = np.array([f for f in faces if len(f) == 3])
        a, b, c = (self.flat[self.faces[:, k]] for k in range(3))
        turned = np.cross(b - a, c - a)[:, 2] < 0
        self.faces[turned] = self.faces[turned][:, ::-1]

    def fall(self, start, **how):
        self.settle(start, lambda sim: sim.floor(0.0, gap=0.3, friction=30.0), **how)
        self.p[:, 2] = np.maximum(self.p[:, 2] - np.percentile(self.p[:, 2], 4), 0.02)
        return self

    def settle(self, start, things, frames=55, bending=2.5, thickness=0.9, mass=0.3, pins=None):
        """Lets the cloth come to rest on what `things(simulation)` puts there."""
        sim = cs.ClothSim(0.02)
        things(sim)
        cloth = sim.cloth("Dropped", start, self.faces, rest=self.flat, pins=pins, thickness=thickness, self_collision=False, quality=7, mass=mass, tension=20.0,
                          compression=18.0, shear=8.0, bending=bending, friction=30.0, air=2.0)
        sim.run(frames)
        p = sim.positions(cloth)
        sim.close()
        # Finer and smooth, with the flat cut refined in the same way.
        fine = []
        for name, verts in (("Fallen", p), ("Flat", self.flat)):
            obj = sl.subdivide(sl.make_mesh(name, verts, self.faces), 1)
            fine.append((sl.vertices(obj), np.array(sl.face_indices(obj))))
            tk.bpy.data.objects.remove(obj)
        (self.p, self.quads), (self.cut, _) = fine
        self.n = sl.vertex_normals(self.p, self.quads)
        self.triangles = np.vstack([self.quads[:, :3], self.quads[:, [0, 2, 3]]])
        self.tree = BVHTree.FromPolygons([Vector((x, y, 0.0)) for x, y, _ in self.cut], self.triangles.tolist())
        return self

    def at(self, points):
        """Where points of the flat cut are now, and which way the cloth faces there."""
        out_p, out_n = [], []
        for x, y in np.asarray(points, float)[:, :2]:
            hit, _, index, _ = self.tree.find_nearest(Vector((x, y, 0.0)))
            t = self.triangles[index]
            a, b, c = self.cut[t, :2]
            m = np.column_stack([b - a, c - a])
            v, w = np.linalg.solve(m, np.array(hit)[:2] - a) if abs(np.linalg.det(m)) > 1e-9 else (0.0, 0.0)
            share = np.array([1 - v - w, v, w])
            out_p.append(share @ self.p[t])
            out_n.append(share @ self.n[t])
        out_n = np.array(out_n)
        return np.array(out_p), out_n / np.linalg.norm(out_n, axis=1, keepdims=True)

    def body(self, name, slots, pick, thick=0.7, on_floor=True):
        """The cloth itself. `pick(x, y)` gives the slot index for points of the flat cut."""
        edge = sl.smoothstep(0.0, 1.6, to_outline(self.cut[:, :2], self.outline))
        self.up = thick / 2 * (0.45 + 0.55 * edge)
        fuzz = 0.10 * sl.fbm(self.p / 2.2, 3, seed=7)
        verts, faces, front = sl.thicken(self.p + self.n * (self.up + fuzz)[:, None], self.quads, self.up, self.up * 0.9, self.n)
        if on_floor:
            verts[:, 2] = np.maximum(verts[:, 2], 0.02)
        middle = self.cut[self.quads].mean(axis=1)
        index = np.asarray(pick(middle[:, 0], middle[:, 1]), int)
        around = np.zeros(len(faces) - 2 * len(self.quads), int)
        obj = sl.make_mesh(name, verts, faces, face_slots=(slots, np.concatenate([index, index, around])))
        self.top = 2.0 * self.up + fuzz
        return sl.recalc(sl.set_uv(obj, np.vstack([self.cut[:, :2], self.cut[:, :2] * [-1, 1]])))

    def height(self, points):
        """Distance from the middle layer to the visible top of the cloth."""
        tree = [self.tree.find_nearest(Vector((x, y, 0.0)))[2] for x, y in np.asarray(points, float)[:, :2]]
        return self.top[self.triangles[tree]].mean(axis=1)

    def wrap(self, obj, lift=0.0):
        """Sews a flat object, made on z = 0 in the cut, onto the cloth."""
        v = sl.vertices(obj)
        p, n = self.at(v)
        return sl.set_vertices(obj, p + n * (v[:, 2] + self.height(v) + lift)[:, None])

    def stitches(self, line, color, length=0.4, gap=0.22, thick=0.08, closed=False):
        line = sl.resample(np.asarray(line, float)[:, :2], max(12, int(np.linalg.norm(np.diff(line, axis=0), axis=1).sum() / 0.7)), closed=closed)
        p, n = self.at(line)
        return fw.stitch_line("Stitch", p + n * (self.height(line) + 0.02)[:, None], n, color, length, gap, thick)

    def band(self, name, line, width, thick, slot, color, ribs=0.0):
        """A ribbed band along a line of the cut: neck, waist. `ribs` = distance between two ribs."""
        line = np.asarray(line, float)[:, :2]
        length = np.linalg.norm(np.diff(line, axis=0), axis=1).sum()
        count = max(12, int(length / (ribs / 5 if ribs else 0.8)))
        line = sl.resample(line, count)[:, :2]
        run = np.gradient(line, axis=0)
        side = np.stack([run[:, 1], -run[:, 0]], -1) / np.linalg.norm(run, axis=1, keepdims=True)
        t = np.linspace(-0.5, 0.5, 8)
        grid = np.empty((count, 8, 3))
        grid[..., :2] = line[:, None] + side[:, None] * (t * width)[None, :, None]
        arch = np.sqrt(np.clip(1 - (2 * np.abs(t)) ** 4, 0, 1))
        rib = 0.09 * np.cos(np.arange(count) / 5 * 2 * np.pi) if ribs else np.zeros(count)
        grid[..., 2] = (thick + rib)[:, None] * arch[None] - 0.06
        obj = sl.make_mesh(name, grid.reshape(-1, 3), sl.grid_faces(count, 8), slot, color)
        along = np.linspace(0, length, count)
        sl.set_uv(obj, np.stack([np.tile(t * width, count), np.repeat(along, 8)], -1))
        return sl.recalc_up(self.wrap(obj))


def crumple(flat, size, amount, height, seed):
    """Start positions: the cut pushed together here and there, and lifted in soft waves."""
    p = flat.copy()
    for k in range(2):
        p[:, k] += amount * sl.fbm(flat / size + [17.0 * k, 3.0, 0.0], 2, seed=seed + k)
    p[:, 2] = 1.2 + height * np.clip(0.5 + sl.fbm(flat / (size * 0.8) + 9.0, 2, seed=seed + 5), 0, 1.6)
    return p


def turned(p, centre, degrees, share):
    """Turns points around `centre`, each by its `share` (0..1) of the angle."""
    a = np.radians(degrees) * share
    d = p[:, :2] - centre
    q = p.copy()
    q[:, 0] = centre[0] + d[:, 0] * np.cos(a) - d[:, 1] * np.sin(a)
    q[:, 1] = centre[1] + d[:, 0] * np.sin(a) + d[:, 1] * np.cos(a)
    return q


def finish(name, parts, shots, solid_from=None, step=1.3, soft_edge=2.6):
    """`solid_from` is the part that cars drive over; it goes to the middle. Without it nothing can be touched."""
    if solid_from:
        shift = sl.centre(solid_from)
        for o in parts:
            if o is not solid_from:
                sl.move(o, shift)
        sl.top_solid([solid_from], "Fabric", step, 2, soft_edge=soft_edge)
    obj = tk.join("Thing", parts)
    sl.report([obj], name)
    tk.shade(obj, 60)
    tk.export("soft/" + name)
    if tk.wants_preview():
        if not solid_from:
            sl.move(obj, [0.0, 0.0, 0.1 - sl.vertices(obj)[:, 2].min()])
        for k, (eye, target, fov) in enumerate(shots):
            sl.shoot(f"{name}_{k}", eye, target, fov)


def rocket(cloth, at, size):
    """An original toy rocket as a print: body, nose, fins, window, flame."""
    s = np.linspace(0, 1, 24)
    half = 2.1 * np.sin(np.pi * np.clip(0.16 + 0.84 * s, 0, 1)) ** 0.75
    body = np.column_stack([half, -4.6 + 10.4 * s])
    nose = body[body[:, 1] > 2.9]
    shapes = [
        ("Flame", np.array([(-1.0, -4.6), (-1.35, -6.2), (-0.55, -5.9), (0.0, -7.9), (0.55, -5.9), (1.35, -6.2), (1.0, -4.6)]), MUSTARD, 0.05),
        ("Fin", np.array([(1.4, -1.6), (3.9, -4.6), (3.7, -6.0), (1.2, -4.4)]), RED, 0.06),
        ("Fin", np.array([(-1.4, -1.6), (-1.2, -4.4), (-3.7, -6.0), (-3.9, -4.6)]), RED, 0.06),
        ("Body", np.vstack([body, body[::-1] * [-1, 1]]), CREAM, 0.09),
        ("Nose", np.vstack([nose, nose[::-1] * [-1, 1]]), RED, 0.12),
        ("Rim", sl.disc(1.15, 28) + [0.0, 1.0], MUSTARD, 0.12),
        ("Window", sl.disc(0.8, 24) + [0.0, 1.0], NAVY, 0.15),
    ]
    c, d = math.cos(0.32), math.sin(0.32)
    turn = np.array([[c, d], [-d, c]])
    return [cloth.wrap(sl.flat_shape(n, (np.asarray(o) @ turn) * size + at, thick, "Canvas", color, edge=0.55), -0.02) for n, o, color, thick in shapes]


def tshirt():
    """A T-shirt with a rocket, dropped on its back."""
    sl.start()
    outline = mirrored([(0, 21.4), (4.2, 21.6), (7.7, 22.8), (18.6, 19.8), (31.2, 11.2), (27.0, 3.8), (18.6, 9.0), (18.2, -8.0), (19.0, -26.0), (0, -26.8)])
    neck = lambda x: 22.8 - 7.0 * np.sqrt(np.clip(1 - (np.asarray(x) / 7.7) ** 2, 0, 1))
    bow = 7.7 * np.sin(np.linspace(-np.pi / 2, np.pi / 2, 40))
    cloth = Dropped(outline, step=1.65, line=np.stack([bow, neck(bow)], -1))
    flat = cloth.flat
    start = crumple(flat, 11.0, 3.4, 3.0, seed=3)
    start = turned(start, (18.0, 13.0), 38.0, sl.smoothstep(17.0, 23.0, flat[:, 0]))
    start = turned(start, (0.0, -8.0), -20.0, sl.smoothstep(4.0, -18.0, flat[:, 1]))
    cloth.fall(start)
    inner = lambda x, y: np.where((np.abs(x) < 7.7) & (y > neck(x)), 1, 0)
    body = cloth.body("Shirt", [("BedSheet", TEAL), ("BedSheet", "#28625f")], inner)
    parts = [body]
    a = np.linspace(-np.pi, 0, 60)
    parts.append(cloth.band("Neck", np.stack([8.4 * np.cos(a), 22.6 + 7.7 * np.sin(a)], -1), 1.7, 0.24, "BedSheet", CREAM, ribs=0.42))
    parts.append(cloth.stitches([(-18.4, -24.6), (0, -25.4), (18.4, -24.6)], CREAM))
    for side in (-1, 1):
        parts.append(cloth.stitches([(side * 29.7, 11.0), (side * 26.0, 4.9)], CREAM))
        parts.append(cloth.stitches([(side * 17.6, 19.2), (side * 17.0, 14.0), (side * 17.9, 9.8)], "#2f7572"))
    parts.append(cloth.wrap(sl.flat_shape("Label", np.array([(-1.6, 19.2), (1.6, 19.2), (1.6, 21.2), (-1.6, 21.2)]), 0.1, "ColorLeather", CREAM, edge=0.6), 0.02))
    parts += rocket(cloth, np.array([0.0, 2.4]), 1.25)
    finish("tshirt", parts, [((-30, -46, 30), (0, 0, 0), 48), ((8, -44, 7), (0, 0, 1.5), 48)], body)


TROUSERS = mirrored([(0, 40.6), (15.6, 41.4), (18.6, 30.0), (19.4, 18.0), (18.6, -40.0), (6.6, -41.0), (2.2, 10.0), (0.0, 13.0)])


def waistline(x):
    """Upper edge of the front, seen in the flat cut. Above it lies the inner side of the back."""
    return 37.0 + 4.0 * (np.asarray(x) / 15.6) ** 2


def trousers():
    x = np.linspace(-15.3, 15.3, 40)
    return Dropped(TROUSERS, step=1.85, line=np.stack([x, waistline(x)], -1))


def jeans_floor():
    """Trousers, left where they came off."""
    sl.start()
    cloth = trousers()
    flat = cloth.flat
    x, y = flat[:, 0], flat[:, 1]
    start = crumple(flat, 13.0, 4.2, 4.2, seed=11)
    start[:, 1] = 13.0 + (start[:, 1] - 13.0) * 0.86
    right, left = sl.smoothstep(-1.0, 3.0, x), sl.smoothstep(1.0, -3.0, x)
    start = turned(start, (9.0, 14.0), 26.0, right * sl.smoothstep(18.0, 6.0, y))
    knee = np.array([22.0, -8.0])
    start = turned(start, knee, -62.0, right * sl.smoothstep(-6.0, -20.0, y))
    start = turned(start, (-9.0, 14.0), -13.0, left * sl.smoothstep(18.0, 4.0, y))
    cloth.fall(start, bending=5.0, thickness=1.2, mass=0.5)
    parts = denim(cloth)
    finish("jeans_floor", parts, [((-34, -56, 36), (0, 0, 0), 56), ((10, -58, 9), (0, 0, 1.5), 52)], parts[0])


def jeans_chair():
    """Trousers over the back of the chair. The rail runs along X, the origin is the middle of its top. The legs hang on
    the near side (-Y), the waist with the pockets on the other."""
    sl.start()
    cloth = trousers()
    x, y = cloth.flat[:, 0], cloth.flat[:, 1]
    fold, bend = 21.0, 1.9
    s = y - fold + 0.12 * x
    a = np.clip(s / bend, -np.pi / 2, np.pi / 2)
    rest = np.maximum(np.abs(s) - bend * np.pi / 2, 0.0)
    wave = sl.fbm(np.column_stack([x / 5.0, y / 60.0, np.sign(s) * 3.0]), 2, seed=21) * sl.smoothstep(2.0, 26.0, np.abs(s))
    narrow = 0.94 - 0.08 * sl.smoothstep(0.0, 40.0, -s)
    start = np.column_stack([x * narrow, bend * np.sin(a) + np.sign(s) * (0.6 + 3.6 * np.maximum(wave, -0.35)), bend * np.cos(a) - bend + 0.7 - rest])

    def chair(sim):
        sim.box("Rail", (-20.0, -1.0, -8.0), (20.0, 1.0, -0.05), gap=0.25, friction=30.0)
        sim.box("Spindles", (-18.5, -0.8, -44.0), (18.5, 0.8, -8.0), gap=0.25)
    cloth.settle(start, chair, frames=60, bending=4.0, thickness=0.8, mass=0.5, pins=(np.abs(s) < 1.0).astype(float))
    finish("jeans_chair", denim(cloth, on_floor=False), [((-46, -74, 62), (0, 0, 24), 46), ((50, 70, 50), (0, 0, 22), 46)])


def denim(cloth, on_floor=True):
    """The cloth of the trousers with everything that is sewn on; the cloth comes first."""
    pick = lambda q, r: np.where(r > waistline(q), 1, 0)
    # Worn creases at the hips, behind the knees and above the hem.
    v = cloth.cut
    knee = sum(k * np.exp(-(((v[:, 1] - at) / wide) ** 2)) for at, wide, k in ((22.0, 5.0, 0.8), (-6.0, 7.0, 1.0), (-35.0, 4.0, 0.7)))
    crease = 0.95 * knee * (sl.ridged(v / [7.0, 2.6, 1.0], 2, seed=9) - 0.45) + 0.4 * (sl.ridged(v / [9.0, 5.0, 1.0], 2, seed=4) - 0.45)
    cloth.p = cloth.p + cloth.n * crease[:, None]
    body = cloth.body("Jeans", [("Denim", None), ("Denim", "#a9b4cc")], pick, thick=1.1, on_floor=on_floor)
    parts, amber = [body], "#d99a3c"
    edge = np.linspace(-15.4, 15.4, 40)
    waist = np.stack([edge, waistline(edge) - 1.6], -1)
    parts.append(cloth.band("Waist", waist, 3.2, 0.22, "Denim", None))
    for shift in (-0.05, -3.1):
        parts.append(cloth.stitches(np.stack([edge, waistline(edge) + shift], -1), amber, 0.42, 0.24))
    parts.append(cloth.stitches([(2.6, 33.6), (2.5, 25.0), (1.4, 21.0), (0.0, 19.6)], amber))
    for side in (-1, 1):
        parts.append(cloth.stitches([(side * 7.4, 33.9), (side * 8.6, 30.0), (side * 12.0, 27.4), (side * 17.6, 26.8)], amber))
        parts.append(cloth.stitches([(side * 18.0, 24.0), (side * 18.4, 10.0), (side * 17.6, -38.0)], amber))
        parts.append(cloth.stitches([(side * 17.6, -38.4), (side * 7.6, -39.2)], amber))
        for q in (6.6, 14.2):
            loop = np.array([(side * q, waistline(q) - 3.4), (side * q, waistline(q) + 0.2)])
            parts.append(cloth.band("Loop", loop, 1.0, 0.42, "Denim", "#dfe6f8"))
    button = cloth.at([(0.4, waistline(0.4) - 1.6)])
    parts += sl.listed(sewing.button("Button", button[0][0] + button[1][0] * 1.2, button[1][0], 0.85, "Brass", None))
    return parts


def cushion(name, size, color, trim, seed, deco):
    sl.start()
    p, faces, uv, seam = cushions.pillow(*size, pressure=9.0, step=1.05, seed=seed, plump=5.5, bending=0.6)
    p[:, 2] -= p[:, 2].min()
    slots, pick = deco(uv, faces)
    body = sl.set_uv(sl.make_mesh("Cushion", p, faces, face_slots=(slots, pick)), uv)
    line = sl.resample(p[seam], 150, closed=True)
    parts = [sl.recalc(body), sl.tube_object("Piping", line, 0.42, 7, "Canvas", trim, closed=True)]
    if color:
        top = [0.0, 0.0, 30.0]
        patch = sl.flat_shape("Star", sl.star(5, size[1] * 0.33, size[1] * 0.155, 11), 0.22, "Canvas", color, edge=0.8)
        parts.append(sl.project(patch, [body], top, (1, 0, 0), (0, 1, 0), 0.08))
        inset = sl.star(5, size[1] * 0.33 - 0.75, size[1] * 0.155 - 0.4, 11)
        inset = sl.resample(np.vstack([inset, inset[:1]]), 90)[:, :2]
        q, n = sl.cast([parts[-1], body], np.column_stack([inset, np.full(len(inset), 30.0)]), (0, 0, -1.0))
        parts.append(fw.stitch_line("Stitch", q + n * 0.02, n, trim, 0.55, 0.3, 0.1))
    finish(name, parts, [((-26, -40, 24), (0, 0, 4), 40)], body, step=1.6, soft_edge=1.6)


def cushion_star():
    """A square cushion with a sewn-on star."""
    cushion("cushion_star", (35.0, 35.0), MUSTARD, CREAM, 5, lambda uv, faces: ([("Canvas", NAVY)], np.zeros(len(faces), int)))


def cushion_stripe():
    """An oblong cushion with wide stripes."""
    def deco(uv, faces):
        band = np.floor((uv[faces][:, :, 0].mean(axis=1) + 200.0) / 5.25).astype(int)
        return [("Canvas", RED), ("Canvas", CREAM)], band % 2
    cushion("cushion_stripe", (42.0, 27.0), None, NAVY, 8, deco)


ITEMS = {f.__name__: f for f in (tshirt, jeans_floor, jeans_chair, cushion_star, cushion_stripe)}


def main():
    wanted = [a for a in sys.argv if a in ITEMS]
    for name in wanted or ITEMS:
        ITEMS[name]()


if __name__ == "__main__":
    main()
