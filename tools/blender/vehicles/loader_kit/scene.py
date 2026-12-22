# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Turns groups of pieces into the nodes of a model, checks them, and takes pictures.

A model script defines `make()`, which returns a list of `Node`s, and calls `run`. `make` is called once per
level of detail with `Q.level` set, so coarse levels are built coarse instead of being crushed afterwards.

Script arguments: `--preview` takes the standard pictures, `--views a,b` only some, `--level 2` shows a
coarser level, `--fast` builds one level and exports nothing, `--pose name=0.5` moves a part towards its `_Open` pose,
`--without Part_Hood,Part_SideLeft` leaves nodes out, `--bare` leaves out the stand-in wheels, `--heavy` lists the
pieces with the most triangles.
"""

import math
import os
import sys
import time

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import toylib as tk

from .curve import Q
from .piece import Piece, group, merge

# Share of the most detailed level a coarser one may have; anything above is simplified further.
SHARE = (1.0, 0.42, 0.16, 0.05)


class Node:
    """One movable or removable part. `origin` is a point or "middle". `parent` is the name of another node."""

    def __init__(self, name, parts, origin=(0, 0, 0), parent=None):
        self.name, self.parts, self.origin, self.parent = name, group(parts), origin, parent


class Socket:
    """A named point without a mesh. `X_Open` is the pose a part X reaches at the end of its travel."""

    def __init__(self, name, at, parent=None, turn=(0, 0, 0)):
        self.name, self.at, self.parent, self.turn = name, at, parent, turn


def argument(name, default=None):
    """Value of `--name value` or `--name=value` on the command line."""
    for i, a in enumerate(sys.argv):
        if a == "--" + name and i + 1 < len(sys.argv):
            return sys.argv[i + 1]
        if a.startswith(f"--{name}="):
            return a.split("=", 1)[1]
    return default


def visible(pieces, level):
    small = Q.SMALLEST[level]
    return [p for p in pieces if len(p.f) and (p.keep >= level if p.keep is not None else p.size() >= small)]


def build_mesh(name, pieces, origin):
    """One Blender mesh out of pieces, with materials, centimetre UVs and exact normals."""
    slots = {}
    for p in pieces:
        if p.slot is None:
            raise ValueError(f"{name}: a piece without a material at {p.v.mean(0).round(2)}, size {p.size():.2f}")
        slots.setdefault(p.slot, []).append(p)
    mesh = bpy.data.meshes.new(name)
    v, f, c, m, base = [], [], [], [], 0
    for index, (slot, members) in enumerate(slots.items()):
        mesh.materials.append(tk.material(*slot))
        one = merge(members)
        v.append(one.v)
        f.append(np.where(one.f >= 0, one.f + base, -1))
        c.append(one.c)
        m.append(np.full(len(one.f), index))
        base += len(one.v)
    v, f, c, m = np.vstack(v) - np.asarray(origin, float), np.vstack(f), np.vstack(c), np.concatenate(m)
    corner = f >= 0
    faces = [tuple(int(i) for i in row if i >= 0) for row in f]
    mesh.from_pydata(v.tolist(), [], faces)
    mesh.polygons.foreach_set("material_index", m)
    mesh.polygons.foreach_set("use_smooth", np.ones(len(faces), bool))
    p = v[np.where(corner, f, 0)]
    quad = corner[:, 3]
    n = np.where(quad[:, None], np.cross(p[:, 2] - p[:, 0], p[:, 3] - p[:, 1]), np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]))
    axis = np.abs(n).argmax(1)
    pick = np.array([[1, 2], [0, 2], [0, 1]])[axis]
    uv = np.take_along_axis(p, pick[:, None, :].repeat(4, 1), 2)
    layer = mesh.uv_layers.new(name="UVMap")
    layer.data.foreach_set("uv", uv[corner].reshape(-1).astype(np.float32))
    mesh.normals_split_custom_set(c[corner].tolist())
    mesh.update()
    return mesh


def simplify(mesh, ratio):
    """A lighter copy of a mesh that still is too heavy for its level."""
    obj = bpy.data.objects.new("Simplify", mesh)
    bpy.context.scene.collection.objects.link(obj)
    mod = obj.modifiers.new("Decimate", "DECIMATE")
    mod.ratio = ratio
    graph = bpy.context.evaluated_depsgraph_get()
    out = bpy.data.meshes.new_from_object(obj.evaluated_get(graph), depsgraph=graph)
    bpy.data.objects.remove(obj)
    bpy.data.meshes.remove(mesh)
    out.validate()
    out.polygons.foreach_set("use_smooth", np.ones(len(out.polygons), bool))
    out.set_sharp_from_angle(angle=math.radians(40))
    return out


def triangles(mesh):
    counts = np.empty(len(mesh.polygons), int)
    mesh.polygons.foreach_get("loop_total", counts)
    return int((counts - 2).sum())


def run(relative, make, wheels=None, checks=None, views=None, levels=4):
    """Builds every level of a model, exports it, checks it and takes pictures if asked to."""
    start = time.time()
    tk.start()
    fast = "--fast" in sys.argv
    shown = int(argument("level", "0"))
    wanted = [shown] if fast else list(range(levels))
    objects, detail, counts, origins = {}, {}, {}, {}
    for level in wanted:
        Q.level = level
        for item in make():
            if isinstance(item, Socket):
                if item.name not in objects:
                    objects[item.name] = tk.socket(item.name, item.at, rotation=tuple(math.radians(d) for d in item.turn))
                    origins[item.name] = Vector(item.at)
                    objects[item.name]["parent"] = item.parent or ""
                continue
            pieces = visible(item.parts, level)
            if item.name not in origins:
                if isinstance(item.origin, str):
                    lo = np.min([p.v.min(0) for p in item.parts], 0)
                    hi = np.max([p.v.max(0) for p in item.parts], 0)
                    origins[item.name] = Vector((lo + hi) / 2)
                else:
                    origins[item.name] = Vector(item.origin)
            if not pieces:
                pieces = sorted(item.parts, key=Piece.size)[-1:]
            name = f"{item.name}_LOD{level}"
            mesh = build_mesh(name, pieces, origins[item.name])
            have = triangles(mesh)
            if level == wanted[0]:
                detail[item.name] = (item, have)
            elif have > detail[item.name][1] * SHARE[level] * 1.15 and have > 60:
                mesh = simplify(mesh, max(detail[item.name][1] * SHARE[level], 40) / have)
                mesh.name = name
            counts.setdefault(level, {})[item.name] = triangles(mesh)
            obj = tk.add_object(name, mesh)
            obj.location = origins[item.name]
            obj["parent"] = item.parent or ""
            objects[name] = obj
    # Levels of a child hang below level 0 of its parent, which is the node the game keeps.
    for name, obj in objects.items():
        parent = obj.get("parent")
        if parent:
            holder = objects.get(f"{parent}_LOD{wanted[0]}") or objects[parent]
            obj.parent = holder
            obj.location = Vector(obj.location) - origins[parent]
        del obj["parent"]
    bpy.context.view_layer.update()
    Q.level = wanted[0]
    report(counts, {n: d[0] for n, d in detail.items()}, wanted)
    if "--heavy" in sys.argv:
        heaviest({n: d[0] for n, d in detail.items()})
    if checks:
        checks({n: d[0] for n, d in detail.items()})
    if not fast:
        tk.export(relative)
    print(f"built in {time.time() - start:.1f} s")
    if tk.wants_preview() or argument("views"):
        studio(relative, views or {}, wheels, shown if not fast else wanted[0])


def report(counts, nodes, levels):
    """Triangles, bounds in game axes, and holes per node."""
    lo, hi = np.full(3, 1e9), np.full(3, -1e9)
    for name, node in nodes.items():
        p = np.vstack([q.v for q in node.parts])
        a, b = p.min(0), p.max(0)
        lo, hi = np.minimum(lo, a), np.maximum(hi, b)
        holes = 0
        for q in node.parts:
            n = open_edges(q)
            if n:
                holes += n
                print(f"  OPEN {name}: {q.slot[0]} with {n} open edges, {q.v.min(0).round(2).tolist()} .. {q.v.max(0).round(2).tolist()}")
        tri = " ".join(f"{counts[l].get(name, 0):>6}" for l in levels)
        print(f"  {name:<20}{tri}   right {a[0]:5.2f}..{b[0]:5.2f}  up {a[2]:5.2f}..{b[2]:5.2f}  front {-b[1]:5.2f}..{-a[1]:5.2f}" + (f"  open edges {holes}" if holes else ""))
    size = hi - lo
    total = " ".join(f"{sum(counts[l].values()):>6}" for l in levels)
    print(f"  {'all':<20}{total}   size {size[0]:.2f} wide, {size[2]:.2f} high, {size[1]:.2f} long; up {lo[2]:.2f}..{hi[2]:.2f}, front {-hi[1]:.2f}..{-lo[1]:.2f}")


def heaviest(nodes, count=30):
    """The pieces that cost most: where to look when a model is over its budget."""
    rows = [(q.triangles(), name, q.slot[0], q.v.min(0).round(2), q.v.max(0).round(2)) for name, node in nodes.items() for q in node.parts]
    same = {}
    for n, name, slot, lo, hi in rows:
        entry = same.setdefault((name, slot, n), [0, 0, lo, hi])
        entry[0] += n
        entry[1] += 1
    for (name, slot, n), (total, times, lo, hi) in sorted(same.items(), key=lambda k: -k[1][0])[:count]:
        print(f"  {total:>6} = {times:>3} x {n:<5} {name:<16} {slot:<14} first at {lo.tolist()} .. {hi.tolist()}")


def open_edges(piece):
    f = piece.f
    e = [f[:, [0, 1]], f[:, [1, 2]]]
    tri = f[:, 3] < 0
    e += [f[tri][:, [2, 0]], f[~tri][:, [2, 3]], f[~tri][:, [3, 0]]]
    e = np.sort(np.vstack(e), axis=1)
    _, n = np.unique(e, axis=0, return_counts=True)
    return int(np.sum(n % 2))


# ---------------------------------------------------------------------------------------------
# Checks


def inside_wheel(nodes, wheels, gap=0.015, skip=()):
    """Reports every piece that reaches into the room a wheel needs over its whole travel."""
    bad = 0
    for w in wheels:
        x, y, z = w["pos"]
        r, half, travel = w["radius"] + gap, w["width"] / 2 + gap, w["travel"]
        for name, node in nodes.items():
            if name in skip:
                continue
            for p in node.parts:
                at = np.vstack([p.v, p.v[np.where(p.f >= 0, p.f, p.f[:, :1])].mean(1)])
                near = np.abs(at[:, 0] - x) < half
                dz = at[:, 2] - np.clip(at[:, 2], z - travel, z + travel)
                deep = r - np.hypot(at[:, 1] - y, dz)
                hit = near & (deep > 0)
                if hit.any():
                    k = np.argmax(np.where(hit, deep, -1))
                    bad += 1
                    print(f"  WHEEL ROOM {name}: {p.slot[0]} reaches {deep[k]:.2f} into the wheel at ({x:.2f}, {y:.2f}); point {at[k].round(2)}")
    print("  wheels run free over their whole travel" if not bad else f"  {bad} pieces in the way of wheels")
    return bad


def tree(parts, move=(0, 0, 0)):
    m = merge(group(parts))
    faces = [tuple(int(i) for i in row if i >= 0) for row in m.f]
    return BVHTree.FromPolygons([tuple(p) for p in m.v + np.asarray(move, float)], faces), m


def clash(a, b, moves, label):
    """Reports which pieces of `a` cut into which pieces of `b` while `a` moves through `moves`."""
    a, b = [p for p in a], [p for p in b]
    fixed, _ = tree(b)
    first = np.cumsum([0] + [len(p.f) for p in b])
    found = {}
    for move in moves:
        for i, p in enumerate(a):
            for _, face in tree([p], move)[0].overlap(fixed):
                found.setdefault((i, int(np.searchsorted(first, face, "right")) - 1), []).append(tuple(round(float(k), 2) for k in move))
    for (i, k), at in sorted(found.items()):
        spot = [b[k].v.min(0).round(2).tolist(), b[k].v.max(0).round(2).tolist()]
        print(f"  CLASH {label}: {a[i].slot[0]} of size {np.ptp(a[i].v, axis=0).round(2).tolist()} cuts {b[k].slot[0]} at {spot} in {len(set(at))} of {len(moves)} steps")
    if not found:
        print(f"  {label}: free over the whole range")
    return len(found)


# ---------------------------------------------------------------------------------------------
# Pictures

VIEWS = {
    # name: (direction from the middle to the camera, zoom, target or None, lens)
    "front": ((-0.75, 1.15, 0.5), 1.0, None, 70), "rear": ((0.8, -1.15, 0.55), 1.0, None, 70),
    "side": ((-1.4, 0.0, 0.12), 1.0, None, 90), "top": ((0.0, 0.02, 1.6), 1.0, None, 90),
    "nose": ((0.0, 1.4, 0.16), 0.8, None, 90), "tail": ((0.0, -1.4, 0.2), 0.8, None, 90),
    "low": ((-0.8, 1.1, 0.06), 0.95, None, 50), "under": ((-0.5, 0.8, -1.0), 1.0, None, 70),
    "high": ((-0.7, 0.9, 1.3), 1.0, None, 70), "chase": ((0.12, -1.3, 0.62), 1.2, None, 50),
}


def studio(relative, views, wheels, level, size=(1500, 980), samples=56):
    """Product photos of the model to captures/models/<relative>_<view>.png."""
    scene = bpy.context.scene
    without = [n for n in (argument("without") or "").split(",") if n]
    for obj in list(scene.objects):
        if obj.type != "MESH":
            continue
        stem = obj.name.split(".")[0]
        above = obj.parent.name if obj.parent else ""
        obj.hide_render = not stem.endswith(f"_LOD{level}") or any(k.startswith(n + "_LOD") for n in without for k in (stem, above))
    for pose in (argument("pose") or "").split(","):
        if "=" in pose:
            name, value = pose.split("=")
            end = scene.objects.get(name + "_Open")
            for obj in scene.objects:
                if obj.name.split("_LOD")[0] == name and end:
                    obj.location = obj.location.lerp(end.location, float(value))
                    obj.rotation_mode = "QUATERNION"
                    obj.rotation_quaternion = obj.rotation_quaternion.slerp(end.rotation_euler.to_quaternion(), float(value))
    bpy.context.view_layer.update()
    pts = [obj.matrix_world @ Vector(c) for obj in scene.objects if obj.type == "MESH" and not obj.hide_render for c in obj.bound_box]
    lo = Vector([min(p[i] for p in pts) for i in range(3)])
    hi = Vector([max(p[i] for p in pts) for i in range(3)])
    lo.z = min(lo.z, 0.0)
    center, reach = (lo + hi) / 2, (hi - lo).length
    if wheels and "--bare" not in sys.argv:
        was, Q.level = Q.level, 0
        tk.add_object("StandInWheels", build_mesh("StandInWheels", group(wheels()), (0, 0, 0)))
        Q.level = was

    floor = bpy.data.meshes.new("PreviewFloor")
    s = reach * 14
    floor.from_pydata([(-s, -s, 0), (s, -s, 0), (s, s, 0), (-s, s, 0)], [], [(0, 1, 2, 3)])
    ground = tk.add_object("PreviewFloor", floor)
    m = bpy.data.materials.new("PreviewFloor")
    m.use_nodes = True
    node = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    node.inputs["Base Color"].default_value = (0.3, 0.29, 0.275, 1)
    node.inputs["Roughness"].default_value = 0.42
    floor.materials.append(m)
    for at, power, w, h in (
        ((-1.2, 1.0, 1.5), 1.0, 1.5, 0.8), ((1.9, 0.9, 0.9), 0.42, 0.7, 1.2),
        ((0.5, -1.8, 1.3), 0.7, 1.4, 0.7), ((-1.9, -0.7, 0.8), 0.3, 0.5, 1.2), ((0.0, 0.0, 2.4), 0.5, 2.2, 1.2),
    ):
        light = bpy.data.lights.new("Preview", "AREA")
        light.shape = "RECTANGLE"
        light.energy = 22 * power * reach * reach
        light.size, light.size_y = w * reach, h * reach
        lamp = bpy.data.objects.new("Preview", light)
        scene.collection.objects.link(lamp)
        lamp.location = center + Vector(at) * reach
        lamp.rotation_euler = (center - lamp.location).to_track_quat("-Z", "Y").to_euler()
    world = bpy.data.worlds.new("Preview")
    world.use_nodes = True
    background = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    background.inputs["Color"].default_value = (0.11, 0.115, 0.13, 1)
    scene.world = world
    camera = bpy.data.objects.new("PreviewCamera", bpy.data.cameras.new("PreviewCamera"))
    scene.collection.objects.link(camera)
    camera.data.clip_end, camera.data.clip_start = reach * 60, 0.05
    scene.camera = camera
    tk.use_one_card(scene)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    folder = os.path.join(tk.ROOT, "captures", "models", os.path.dirname(relative))
    os.makedirs(folder, exist_ok=True)
    known = {**VIEWS, **views}
    names = argument("views")
    names = names.split(",") if names else ["front", "rear", "side", "top"]
    tag = argument("tag", "")
    for view in names:
        direction, zoom, target, lens = known[view]
        at = center if target is None else Vector(target)
        ground.hide_render = direction[2] < 0
        away = reach * zoom * 2.0 * lens / 70 if target is None else zoom * lens / 50
        camera.data.lens = lens
        camera.location = at + Vector(direction).normalized() * away
        camera.rotation_euler = (at - camera.location).to_track_quat("-Z", "Y").to_euler()
        path = os.path.join(folder, f"{os.path.basename(relative)}{tag}_{view}.png")
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        print("preview", path)
