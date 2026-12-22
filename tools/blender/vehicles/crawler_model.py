# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Puts kits (crawler_kit.py) and carved pieces (sculpt.py) into the node tree of docs/ART.md and writes the
`.glb` file of a Monster Crawler."""

import json
import os
import struct

import numpy as np
from mathutils import Matrix, Vector

import toylib as tk
from crawler_kit import LEVELS, Kit, soft_normals
from sculpt import Piece, simplify


class Model:
    """The node tree of a vehicle. Written as `.glb` straight from the arrays: Blender would store the shading
    normals rounded and split twice as many vertices."""

    TO_GAME = np.array([[1.0, 0, 0], [0, 0, 1.0], [0, -1.0, 0]])

    def __init__(self):
        self.nodes = []  # dicts: name, parent, world, pieces

    def node(self, name, parts, origin=None, parent=None, aim=None):
        """Merges kits and carved pieces into one node with all levels of detail and returns its index.

        `origin` is the pivot in model space (default: the middle of the bounds). With `aim` the node's own
        -Z (the game's -Y) points at that position, which is what stretched struts need.
        """
        pieces = []
        for part in parts:
            pieces.extend(part.pieces() if isinstance(part, Kit) else [part])
        pieces = _merged(pieces)
        for level in range(1, LEVELS):
            if not any(p.triangles(level) for p in pieces):
                # Too small for this level: a stub of the biggest piece keeps the node alive.
                big = max(pieces, key=lambda p: p.triangles(level - 1))
                v, t, _ = big.levels[level - 1]
                v, t = simplify(v, t, 28)
                big.levels[level] = (v, t, soft_normals(v, t))
        if origin is None:
            every = np.concatenate([p.levels[0][0] for p in pieces if len(p.levels[0][0])])
            origin = (every.min(axis=0) + every.max(axis=0)) / 2
        world = Matrix.Translation(Vector(origin))
        if aim is not None:
            world = world @ Vector((0, 0, -1)).rotation_difference(Vector(aim) - Vector(origin)).to_matrix().to_4x4()
        local = np.array(world.inverted())
        self.nodes.append(dict(name=name, parent=parent, world=world, pieces=[p.moved(local) for p in pieces]))
        return len(self.nodes) - 1

    def end(self, name, at, parent):
        """An empty that moves with a node, at a position in model space."""
        world = Matrix.Translation(Vector(at))
        self.nodes.append(dict(name=name, parent=parent, world=world, pieces=None))
        return len(self.nodes) - 1

    def triangles(self, level=0):
        return sum(p.triangles(level) for n in self.nodes for p in n["pieces"] or [])

    def bounds(self):
        pts = np.concatenate([p.levels[0][0] @ np.array(n["world"])[:3, :3].T + np.array(n["world"])[:3, 3]
                              for n in self.nodes for p in n["pieces"] or [] if len(p.levels[0][0])])
        return pts.min(axis=0), pts.max(axis=0)

    def report(self):
        """Triangles per node and level; struts of the same kind are listed once."""
        for n in self.nodes:
            if n["pieces"] is not None and not any(t in n["name"] for t in ("_FL_", "_RR_", "_RL_")):
                print(f"  {n['name']:<20}", " / ".join(str(sum(p.triangles(i) for p in n["pieces"])) for i in range(LEVELS)))
        lo, hi = self.bounds()
        print("  all together        ", " / ".join(str(self.triangles(i)) for i in range(LEVELS)),
              "triangles, size %.2f x %.2f x %.2f" % tuple(hi - lo), "from", np.round(lo, 2), "to", np.round(hi, 2))

    def save(self, relative):
        """Writes assets/models/<relative>.glb."""
        blob, views, accessors, meshes, materials, nodes = bytearray(), [], [], [], [], []
        names = {}

        def store(array, target, kind, box=False):
            while len(blob) % 4:
                blob.append(0)
            views.append(dict(buffer=0, byteOffset=len(blob), byteLength=array.nbytes, target=target))
            blob.extend(array.tobytes())
            component = {np.dtype("<f4"): 5126, np.dtype("<u2"): 5123, np.dtype("<u4"): 5125}[array.dtype]
            entry = dict(bufferView=len(views) - 1, componentType=component, count=len(array), type=kind)
            if box:
                entry.update(min=[float(v) for v in array.min(axis=0)], max=[float(v) for v in array.max(axis=0)])
            accessors.append(entry)
            return len(accessors) - 1

        def material(slot, color):
            name = slot + (color.lower() if color else "")
            if name not in names:
                names[name] = len(materials)
                look = tk.material(slot, color).diffuse_color
                materials.append(dict(name=name, pbrMetallicRoughness=dict(
                    baseColorFactor=[float(c) for c in look[:3]] + [1.0], metallicFactor=0.0, roughnessFactor=0.5)))
            return names[name]

        first = {}  # our index -> index of its finest level in the file
        children = {}
        for index, n in enumerate(self.nodes):
            parent = n["parent"]
            local = n["world"] if parent is None else self.nodes[parent]["world"].inverted() @ n["world"]
            place = _game_transform(local, self.TO_GAME)
            for level in range(LEVELS if n["pieces"] is not None else 1):
                entry = dict(name=n["name"], **place)
                if n["pieces"] is not None:
                    primitives = []
                    for p in n["pieces"]:
                        if level < len(p.levels) and len(p.levels[level][1]):
                            v, normal, uv, tris = _welded(*p.levels[level])
                            primitives.append(dict(material=material(p.slot, p.color), indices=store(tris, 34963, "SCALAR"), attributes=dict(
                                POSITION=store((v @ self.TO_GAME.T).astype("<f4"), 34962, "VEC3", True),
                                NORMAL=store((normal @ self.TO_GAME.T).astype("<f4"), 34962, "VEC3"),
                                TEXCOORD_0=store(uv.astype("<f4"), 34962, "VEC2"))))
                    if not primitives:
                        continue
                    meshes.append(dict(name=f"{n['name']}_LOD{level}", primitives=primitives))
                    entry.update(name=f"{n['name']}_LOD{level}", mesh=len(meshes) - 1)
                nodes.append(entry)
                first.setdefault(index, len(nodes) - 1)
                children.setdefault(None if parent is None else first[parent], []).append(len(nodes) - 1)
        for index, below in children.items():
            if index is not None:
                nodes[index]["children"] = below
        while len(blob) % 4:
            blob.append(0)
        tree = dict(asset=dict(version="2.0", generator="crawler_kit"), scene=0, scenes=[dict(nodes=children[None])],
                    nodes=nodes, meshes=meshes, materials=materials, accessors=accessors, bufferViews=views,
                    buffers=[dict(byteLength=len(blob))])
        text = json.dumps(tree, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        path = os.path.join(tk.MODELS, relative + ".glb")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as f:
            f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)))
            f.write(struct.pack("<I4s", len(text), b"JSON") + text)
            f.write(struct.pack("<I4s", len(blob), b"BIN\0") + blob)
        print(f"wrote {path} ({os.path.getsize(path) / 1e6:.1f} MB)")
        return path


def _merged(pieces):
    """Joins pieces of the same material: every one of them costs a draw call."""
    groups = {}
    for p in pieces:
        groups.setdefault((p.slot, p.color.lower() if p.color else None), []).append(p)
    out = []
    for (slot, color), group in groups.items():
        whole = Piece(slot, color)
        for level in range(LEVELS):
            vs, ts, ns, base = [np.zeros((0, 3))], [np.zeros((0, 3), dtype=np.int64)], [np.zeros((0, 3, 3))], 0
            for v, t, n in (p.levels[level] for p in group if level < len(p.levels)):
                vs.append(v)
                ts.append(t + base)
                ns.append(n)
                base += len(v)
            whole.levels.append((np.concatenate(vs), np.concatenate(ts), np.concatenate(ns)))
        out.append(whole)
    return out


def _welded(v, t, n):
    """Shared vertices for corners that agree in position, normal and texture coordinate (box projection, in cm)."""
    corners = v[t]
    face = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    axis = np.abs(face).argmax(axis=1)
    uv = np.empty((len(t), 3, 2))
    for k, pair in enumerate(((1, 2), (0, 2), (0, 1))):
        uv[axis == k] = corners[axis == k][:, :, pair]
    rows = np.concatenate([corners.reshape(-1, 3), n.reshape(-1, 3), uv.reshape(-1, 2)], axis=1)
    key = np.empty((len(rows), 7), dtype=np.int32)
    key[:, :3] = np.round(rows[:, :3] * 1e5)
    key[:, 3:6] = np.round(rows[:, 3:6] * 400)
    key[:, 6] = np.repeat(axis, 3)
    packed = np.ascontiguousarray(key).view(np.dtype((np.void, key.dtype.itemsize * 7))).reshape(-1)
    _, first, back = np.unique(packed, return_index=True, return_inverse=True)
    rows = rows[first]
    return rows[:, :3], rows[:, 3:6], rows[:, 6:], back.reshape(-1).astype("<u2" if len(rows) < 65536 else "<u4")


def _game_transform(m, c):
    """Position and rotation of a 4x4 Blender matrix in the axes of the game."""
    m = np.array(m)
    q = Matrix((c @ m[:3, :3] @ c.T).tolist()).to_quaternion()
    out = dict(translation=[round(float(x), 6) for x in c @ m[:3, 3]])
    if abs(q.w) < 1 - 1e-9:
        out["rotation"] = [float(q.x), float(q.y), float(q.z), float(q.w)]
    return out
