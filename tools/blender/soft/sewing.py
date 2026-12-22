# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Clothes from flat patterns: patches of cloth, sewn along shared edges, hung up by the cloth solver.

A `Pattern` holds patches (grids of flat points). `sew` joins the points of two edges. After the simulation
every patch is read back as a grid, made finer with smooth curves and welded into one garment. A `Sheet` puts
pockets, seams, zips and bands on such a grid, addressed in centimetres of the flat pattern.
"""

import numpy as np

import footwear as fw
import softlib as sl

tk = sl.tk


class Pattern:
    def __init__(self):
        self.patches = {}
        self.count = 0
        self.parent = []
        self.flat = []
        self.start = []

    def add(self, name, flat, start, turned=False):
        """`flat` and `start` are grids (rows, columns, 3); `turned` patches face the other way."""
        flat, start = np.asarray(flat, float), np.asarray(start, float)
        ids = np.arange(self.count, self.count + flat.shape[0] * flat.shape[1]).reshape(flat.shape[:2])
        self.patches[name] = (ids, turned)
        self.flat.append(flat.reshape(-1, 3))
        self.start.append(start.reshape(-1, 3))
        self.parent += list(range(self.count, self.count + ids.size))
        self.count += ids.size
        return ids

    def _root(self, i):
        while self.parent[i] != i:
            self.parent[i] = self.parent[self.parent[i]]
            i = self.parent[i]
        return i

    def sew(self, a, b):
        for i, j in zip(np.ravel(a), np.ravel(b)):
            i, j = self._root(int(i)), self._root(int(j))
            self.parent[max(i, j)] = min(i, j)

    def build(self):
        """Returns (start, rest, faces) of the sewn cloth and remembers which point went where."""
        roots = np.array([self._root(i) for i in range(self.count)])
        _, self.index = np.unique(roots, return_inverse=True)
        flat, start = np.vstack(self.flat), np.vstack(self.start)
        share = np.bincount(self.index)[:, None]
        mean = lambda p: np.stack([np.bincount(self.index, p[:, k]) for k in range(3)], -1) / share
        faces = []
        for ids, turned in self.patches.values():
            f = self.index[ids.reshape(-1)[sl.grid_faces(*ids.shape)]]
            faces.append(f[:, ::-1] if turned else f)
        faces = np.vstack(faces)
        # A corner sewn to itself leaves a triangle.
        self.faces = [tuple(dict.fromkeys(f)) for f in faces.tolist()]
        self.faces = [f for f in self.faces if len(f) > 2]
        return mean(start), mean(flat), self.faces

    def pick(self, ids):
        """Indices in the sewn cloth of pattern points."""
        return self.index[np.ravel(ids)]

    def grids(self, positions):
        return {name: np.asarray(positions)[self.index[ids]] for name, (ids, _) in self.patches.items()}

    def flats(self):
        flat = np.vstack(self.flat)
        return {name: flat[ids] for name, (ids, _) in self.patches.items()}


def garment(name, pattern, positions, factor, thick, slot, color, lining, wrinkle=None, lining_below=-45.0, cut=None):
    """One closed skin with lining from all patches; above `lining_below` the inside has the colour of the outside,
    because cloth turned over in the armpits shows there. `cut` = {patch: height} leaves out what is
    below that height of the flat pattern, for a band that replaces the cloth. Returns (object, fine grids, fine flat grids)."""
    grids, flats = pattern.grids(positions), pattern.flats()
    fine, fine_flat, verts, uvs, faces, base = {}, {}, [], [], [], 0
    for k, (patch, (ids, turned)) in enumerate(pattern.patches.items()):
        r, c = (ids.shape[0] - 1) * factor + 1, (ids.shape[1] - 1) * factor + 1
        g, f = sl.refine(grids[patch], r, c), sl.refine(flats[patch], r, c)
        fine[patch], fine_flat[patch] = g, f
        verts.append(g.reshape(-1, 3))
        uvs.append(f.reshape(-1, 3)[:, [0, 2]] * [-1 if turned else 1, 1] + [90.0 * k, 0.0])
        q = sl.grid_faces(r, c)
        if cut and patch in cut:
            q = q[f.reshape(-1, 3)[q][..., 2].mean(axis=1) > cut[patch]]
        faces.append((q[:, ::-1] if turned else q) + base)
        base += r * c
    verts, uvs, faces = np.vstack(verts), np.vstack(uvs), np.vstack(faces)
    # Seams: points of two patches at the same place become one.
    key = np.round(verts / 2e-3).astype(np.int64)
    _, first, back = np.unique(key, axis=0, return_index=True, return_inverse=True)
    back = back.reshape(-1)
    welded, tied = verts[first], back[faces]
    normals = np.zeros_like(welded)
    for tri in (tied[:, [0, 1, 2]], tied[:, [0, 2, 3]]):
        n = np.cross(welded[tri[:, 1]] - welded[tri[:, 0]], welded[tri[:, 2]] - welded[tri[:, 0]])
        for i in range(3):
            np.add.at(normals, tri[:, i], n)
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)
    if wrinkle is not None:
        welded = welded + normals * wrinkle(welded)[:, None]
        offset = 0
        for patch in fine:
            shape = fine_flat[patch].shape
            n = shape[0] * shape[1]
            fine[patch] = welded[back[offset:offset + n]].reshape(shape)
            offset += n
    both, every, front = sl.thicken(welded, tied, 0.0, thick, normals)
    slots = np.where((every >= front).all(axis=1) & (both[every, 2].mean(axis=1) < lining_below), 1, 0)
    obj = sl.make_mesh(name, both, every, face_slots=([(slot, color), lining], slots))
    # UVs per corner, so patches keep their own piece of the cloth.
    mesh = obj.data
    layer = mesh.uv_layers.new(name="UVMap")
    corner = np.empty(len(mesh.loops), np.int32)
    mesh.loops.foreach_get("vertex_index", corner)
    uv = uvs[first][corner % front].astype(np.float32)
    n = faces.size
    uv[:n] = uvs[faces.reshape(-1)]
    uv[n:2 * n] = uvs[faces[:, ::-1].reshape(-1)]
    layer.data.foreach_set("uv", uv.ravel())
    return obj, fine, fine_flat


class Sheet(fw.Upper):
    """Addresses on one simulated patch: (a, b) in 0..1 = column, row; or flat pattern centimetres (x, z)."""

    def __init__(self, grid, flat, outside):
        self.grid, self.flat = np.asarray(grid, float), np.asarray(flat, float)
        n = sl.vertex_normals(self.grid.reshape(-1, 3), sl.grid_faces(*self.grid.shape[:2])).reshape(self.grid.shape)
        self.n = n * (1.0 if (n * np.asarray(outside, float)).sum() > 0 else -1.0)

    def _read(self, field, a, b):
        a, b = np.broadcast_arrays(np.asarray(a, float), np.asarray(b, float))
        flat = fw.bilinear(field, np.stack([np.clip(b, 0, 1).ravel(), np.clip(a, 0, 1).ravel()], -1))
        return flat.reshape(*a.shape, 3)

    def point(self, a, b):
        return self._read(self.grid, a, b)

    def normal(self, a, b):
        n = self._read(self.n, a, b)
        return n / np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-9)

    def address(self, x, z):
        """From flat centimetres to (a, b)."""
        x, z = np.broadcast_arrays(np.asarray(x, float), np.asarray(z, float))
        a, b = np.full(x.shape, 0.5), np.full(x.shape, 0.5)
        width = np.ptp(self.flat[..., 0], axis=1).mean()
        height = np.ptp(self.flat[..., 2], axis=0).mean()
        sx = np.sign(self.flat[0, -1, 0] - self.flat[0, 0, 0]) or 1.0
        sz = np.sign(self.flat[-1, 0, 2] - self.flat[0, 0, 2]) or 1.0
        for _ in range(25):
            here = self._read(self.flat, a, b)
            a = np.clip(a + 0.8 * sx * (x - here[..., 0]) / width, 0, 1)
            b = np.clip(b + 0.8 * sz * (z - here[..., 2]) / height, 0, 1)
        return a, b

    def flat_line(self, points, count=40):
        """A line on the cloth through flat (x, z) points: (positions, normals)."""
        line = sl.resample(np.asarray(points, float), count)
        a, b = self.address(line[:, 0], line[:, 1])
        return self.point(a, b), self.normal(a, b)

    def strip(self, name, points, width, thick, slot, color=None, count=40, lift=0.0):
        """A tape sewn along flat (x, z) points."""
        p, n = self.flat_line(points, count)
        tangent = np.gradient(p, axis=0)
        return sl.ribbon_object(name, p + n * (thick * 0.4 + lift), np.cross(n, tangent), width, thick, slot, color)

    def thread(self, name, points, color, count=80, out=0.02, **kind):
        p, n = self.flat_line(points, count)
        return fw.stitch_line(name, p + n * out, n, color, **kind)

    def pocket(self, name, corners, slot, color, thick=0.3, stitch=None, count=(22, 20), base=0.0, inset=0.6):
        """A sewn-on piece. `corners` are flat (x, z): lower left, lower right, upper right, upper left, or four
        borders with more points (bottom, right, top, left as in `Upper.patch`)."""
        if len(corners) == 4 and np.ndim(corners[0]) == 1:
            ll, lr, ur, ul = corners
            corners = ([ll, lr], [lr, ur], [ul, ur], [ll, ul])
        border = []
        for line in corners:
            line = np.asarray(line, float)
            a, b = self.address(line[:, 0], line[:, 1])
            border.append(np.stack([a, b], -1).tolist())
        return self.patch(name, tuple(border), slot, color, thick=thick, count=count, stitch=stitch, seams=inset, base=base)


def button(name, at, normal, radius, slot, color, thick=0.35, rim=True):
    """A snap or a sewn button, lying on the cloth."""
    normal = np.asarray(normal, float) / np.linalg.norm(normal)
    side = np.cross(normal, [0.0, 0.0, 1.0] if abs(normal[2]) < 0.9 else [1.0, 0.0, 0.0])
    side /= np.linalg.norm(side)
    up = np.cross(normal, side)
    a = np.linspace(0, 2 * np.pi, 18, endpoint=False)
    profile = [(1.0, -0.1), (1.0, 0.7), (0.9, 1.0), (0.72, 1.0), (0.62, 0.7), (0.3, 0.72)] if rim else [(1.0, -0.1), (0.96, 0.6), (0.8, 0.9), (0.4, 1.0)]
    loops = [np.asarray(at) + radius * r * (np.cos(a)[:, None] * side + np.sin(a)[:, None] * up) + normal * thick * h for r, h in profile]
    verts, faces = sl.skin(np.array(loops), last_cap=True)
    obj = sl.make_mesh(name, verts, faces, slot, color)
    sl.face_away(obj, np.asarray(at) - normal * 3.0)
    tk.uv_cm(obj)
    return obj


def zipper(points, normals, tape_color, slot="BrushedSteel", pitch=0.42, open_from=None):
    """Two tapes and their teeth along a line. Returns objects."""
    points, normals = np.asarray(points, float), np.asarray(normals, float)
    tangent = np.gradient(points, axis=0)
    side = np.cross(normals, tangent)
    side /= np.linalg.norm(side, axis=1, keepdims=True)
    parts = [sl.ribbon_object("ZipTape", points + normals * 0.1, side, 2.6, 0.16, "Canvas", tape_color)]
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
    s = np.arange(pitch, along[-1] - pitch, pitch)
    read = lambda field: np.stack([np.interp(s, along, field[:, k]) for k in range(3)], -1)
    p, n, w = read(points), read(normals), read(side)
    t = np.cross(w, n)
    flip = np.where(np.arange(len(s)) % 2 == 0, 1.0, -1.0)[:, None]
    middle = p + w * flip * 0.16 + n * 0.24
    pick = np.array([[x, y, z] for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)], float) * [0.3, 0.13, 0.1]
    verts = middle[:, None] + pick[None, :, :1] * w[:, None] + pick[None, :, 1:2] * t[:, None] + pick[None, :, 2:] * n[:, None]
    box = np.array([(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)])
    faces = (box[None] + np.arange(len(s))[:, None, None] * 8).reshape(-1, 4)
    teeth = sl.recalc(sl.make_mesh("Teeth", verts.reshape(-1, 3), faces, slot, None, smooth=False))
    tk.uv_cm(teeth)
    parts.append(teeth)
    return parts
