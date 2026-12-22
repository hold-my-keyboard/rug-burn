# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Turns pieces into the named nodes of a vehicle model, with materials, UVs and levels of detail.

    body = Node("Body")
    body.add("Chrome", dome(0.2, 0.1), matrix((0, 1, 2)))
    body.sheet(panel(...))
    body.build()

Pieces are given in vehicle coordinates. A node with an origin (`at`) keeps its mesh where it is and turns
around that point in the game.
"""

import os

import bpy
import numpy as np

import toylib as tk
from tank_geo import face_vectors, join, soft_normals, unit

# How many levels of detail a piece is part of: 0 only up close, 3 always. Small things vanish early instead
# of being ground down to splinters.
TINY, SMALL, MEDIUM, LARGE = 0, 1, 2, 3
FAR = 100  # only in the last level: closes a hole whose grille is gone by then
# Triangles of levels 1 to 3 compared with level 0 (docs/ART.md).
SHARES = (1.0, 0.40, 0.15, 0.05)
FEWEST = 24  # below this a small node falls apart


class Node:
    def __init__(self, name, at=None):
        self.name = name
        self.origin = at
        self.items = []

    def add(self, slot, piece, m=None, keep=LARGE):
        """Adds a piece to a material slot (`Chrome`, `ColorPlastic#ff8800`), placed by a matrix or a vector."""
        if piece is None or len(piece.sizes) == 0:
            return self
        if m is not None:
            piece = piece.at(m) if len(m) == 3 else piece.moved(m)
        if not (np.isfinite(piece.v).all() and np.isfinite(piece.n).all()):
            raise ValueError(f"{self.name}: a {slot} piece has broken points, probably two equal ones in a path")
        self.items.append((slot, piece, keep))
        return self

    def sheet(self, parts, m=None, keep=LARGE):
        """Adds the result of `tank_surf.panel`."""
        for slot, piece in parts:
            self.add(slot, piece, m, keep)
        return self

    def many(self, slot, piece, places, keep=SMALL):
        """Adds one piece in many places."""
        if len(places):
            self.add(slot, join([piece.moved(m) for m in places]), keep=keep)
        return self

    def mirror(self, start=0):
        """Adds the mirror image (across x = 0) of everything added since item `start`."""
        self.items += [(slot, piece.mirrored(), keep) for slot, piece, keep in self.items[start:]]
        return self

    def merge(self, other, m=None):
        """Takes over all items of another node."""
        for slot, piece, keep in other.items:
            self.add(slot, piece, m, keep)
        return self

    def level(self, level):
        """The items that are part of a level of detail."""
        return [item for item in self.items if (level == len(SHARES) - 1 if item[2] == FAR else item[2] >= level)]

    def triangles(self):
        return sum(piece.triangles() for _, piece, _ in self.level(0))

    def bounds(self):
        low = np.min([p.v.min(axis=0) for _, p, _ in self.items], axis=0)
        high = np.max([p.v.max(axis=0) for _, p, _ in self.items], axis=0)
        return low, high

    def build(self, levels=4):
        """Makes the Blender objects `<name>_LOD0` and so on. Returns the first."""
        low, high = self.bounds()
        at = np.asarray(self.origin if self.origin is not None else (low + high) / 2, dtype=float)
        first = None
        full = self.triangles()
        for level in range(levels):
            items = self.level(level) or self.items
            mesh = _mesh(f"{self.name}_LOD{level}", items, at)
            count = sum(piece.triangles() for _, piece, _ in items)
            goal = max(full * SHARES[level], FEWEST)
            if level and count > goal:
                mesh = _simpler(mesh, goal / count)
            obj = tk.add_object(mesh.name, mesh)
            obj.location = at
            first = first or obj
        return first


def finish(nodes, model):
    """Builds all parts and writes the .glb. `LEVELS=1` in front of the command builds only the finest level for a quick
    look and leaves the .glb alone: the game needs all of them."""
    levels = int(os.environ.get("LEVELS", len(SHARES)))
    for node in nodes:
        node.build(levels=levels)
    if levels == len(SHARES):
        tk.export(model)
    else:
        print(f"{levels} of {len(SHARES)} levels, {model}.glb is left as it was")


def _uv(piece):
    """Box projection by the direction of each face, one unit per centimetre. Grain runs along V."""
    vectors, face_of, _, _ = face_vectors(piece.v, piece.loops, piece.sizes)
    p = piece.v[piece.loops]
    if piece.grain is not None:
        along = p @ piece.grain
        side = unit(np.cross(piece.grain, vectors))
        return np.stack(((p * side[face_of]).sum(axis=1), along), axis=1)
    axis = np.abs(vectors).argmax(axis=1)[face_of]
    u = np.where(axis == 0, p[:, 1], p[:, 0])
    v = np.where(axis == 2, p[:, 1], p[:, 2])
    return np.stack((u, v), axis=1)


def _mesh(name, items, origin):
    slots = list(dict.fromkeys(slot for slot, _, _ in items))
    everything = join([piece for _, piece, _ in items])
    verts = everything.v - origin
    mesh = bpy.data.meshes.new(name)
    starts = everything.starts().tolist()
    corner = everything.loops.tolist()
    faces = [corner[s : s + n] for s, n in zip(starts, everything.sizes.tolist())]
    mesh.from_pydata(verts.tolist(), [], faces, shade_flat=False)
    if len(mesh.polygons) != len(faces):
        raise ValueError(f"{name}: broken faces")
    index = np.concatenate([np.full(len(piece.sizes), slots.index(slot)) for slot, piece, _ in items])
    mesh.polygons.foreach_set("material_index", index.astype(np.int32))
    for slot in slots:
        kind, _, color = slot.partition("#")
        mesh.materials.append(tk.material(kind, f"#{color}" if color else None))
    layer = mesh.uv_layers.new(name="UVMap")
    layer.uv.foreach_set("vector", np.concatenate([_uv(piece) for _, piece, _ in items]).astype(np.float32).ravel())
    mesh.normals_split_custom_set(everything.n.tolist())
    return mesh


def _simpler(mesh, ratio):
    """Fewer triangles, then fresh normals."""
    obj = tk.add_object("Simpler", mesh)
    obj = tk.modify(obj, "DECIMATE", ratio=max(ratio, 0.01))
    small = obj.data
    bpy.data.objects.remove(obj)
    name = mesh.name
    if small != mesh:
        bpy.data.meshes.remove(mesh)
        small.name = name  # the game finds the levels by their exact names
    small.validate()
    v = np.empty(len(small.vertices) * 3)
    small.vertices.foreach_get("co", v)
    loops = np.empty(len(small.loops), dtype=np.int64)
    small.loops.foreach_get("vertex_index", loops)
    sizes = np.empty(len(small.polygons), dtype=np.int64)
    small.polygons.foreach_get("loop_total", sizes)
    small.normals_split_custom_set(soft_normals(v.reshape(-1, 3), loops, sizes, 50.0).tolist())
    return small


def check(nodes, size, limit=(40_000, 110_000)):
    """Prints what is in the model and complains about broken promises: size box, thin or open pieces."""
    low = np.min([n.bounds()[0] for n in nodes], axis=0)
    high = np.max([n.bounds()[1] for n in nodes], axis=0)
    total = sum(n.triangles() for n in nodes)
    width, height, length = size
    print(f"box {np.round(low, 2)} to {np.round(high, 2)}, allowed {width} x {length} x {height}")
    for node in nodes:
        slots = {}
        for slot, piece, _ in node.level(0):
            slots[slot] = slots.get(slot, 0) + piece.triangles()
        print(f"  {node.name:<18} {node.triangles():>7}  {slots}")
    print(f"  total {total} triangles")
    if os.environ.get("HEAVY"):
        items = [(piece.triangles(), node.name, slot, np.round(np.concatenate(piece.bounds()), 2)) for node in nodes for slot, piece, _ in node.items]
        for item in sorted(items, key=lambda i: -i[0])[: int(os.environ["HEAVY"])]:
            print("   ", *item)
    slack = 0.02
    if max(-low[0], high[0]) > width / 2 + slack or max(-low[1], high[1]) > length / 2 + slack or high[2] > height + slack:
        print("  WARNING: outside the size box")
    if not limit[0] <= total <= limit[1]:
        print(f"  WARNING: triangle budget is {limit[0]} to {limit[1]}")
