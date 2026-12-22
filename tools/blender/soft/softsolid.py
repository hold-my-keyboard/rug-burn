# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Collision shapes, measured from the finished models."""

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from softshape import face_indices, grid_faces, make_mesh, remesh, tk, smooth_shape, triangulate, vertices, weld


def solid(name, verts, faces, ground="Fabric", exact=True, tag=None):
    """A collision object. `exact` gives `SolidMesh_<Ground>` (exact triangles, for things that never
    move), otherwise `Solid_<Ground>` (convex hull). Never drawn by the game."""
    full = ("SolidMesh_" if exact else "Solid_") + ground + (f"_{tag}" if tag else "")
    if not exact:
        bm = bmesh.new()
        for v in np.asarray(verts):
            bm.verts.new(Vector(v))
        bmesh.ops.convex_hull(bm, input=bm.verts)
        mesh = bpy.data.meshes.new(full)
        bm.to_mesh(mesh)
        bm.free()
        obj = tk.add_object(full, mesh)
    else:
        obj = make_mesh(full, verts, faces, smooth=False)
        obj.data.validate()
    obj.hide_render = True
    obj.display_type = "WIRE"
    return obj


def hull_of(obj, ground="Fabric", tag=None, keep=None):
    """A convex hull collision shape of an object's vertices."""
    return solid(obj.name, vertices(obj), None, ground, exact=False, tag=tag)


def search_trees(objects):
    return [BVHTree.FromPolygons([Vector(v) for v in vertices(o)], face_indices(o)) for o in objects]


def height_map(objects, xs, ys, above=300.0):
    """The top of visible objects on a grid, NaN where there is nothing."""
    trees = search_trees(objects)
    z = np.full((len(xs), len(ys)), np.nan)
    down = Vector((0.0, 0.0, -1.0))
    for i, x in enumerate(xs):
        for j, y in enumerate(ys):
            for tree in trees:
                hit = tree.ray_cast(Vector((x, y, above)), down)[0]
                if hit is not None and not z[i, j] > hit.z:
                    z[i, j] = hit.z
    return z


def smooth_map(z, rounds):
    """Blurs a height grid without touching its holes."""
    z = z.copy()
    for _ in range(rounds):
        solid_ = np.isfinite(z)
        total, weight = np.where(solid_, z, 0.0) * 2.0, solid_ * 2.0
        for axis in (0, 1):
            for step in (-1, 1):
                moved, there = np.roll(np.where(solid_, z, 0.0), step, axis), np.roll(solid_, step, axis)
                edge = [slice(None), slice(None)]
                edge[axis] = 0 if step == 1 else -1
                there[tuple(edge)] = False
                total, weight = total + moved * there, weight + there
        z = np.where(solid_, total / np.maximum(weight, 1e-9), np.nan)
    return z


def top_solid(objects, ground="Fabric", step=0.8, rounds=1, floor=0.0, tag="top", fill=0.0, soft_edge=0.0, core=0.0):
    """Collision shape for things a car drives over: the measured top, with walls down to the floor around
    it. Holes smaller than a cell close by themselves; `fill` raises everything lower than that height. The outer
    `soft_edge` cm give way like thick cloth under a wheel: they start low, so that nobody hits a kerb. `core` (0.5)
    puts a convex block inside a round body, that high as a share of its height: exact triangles are only a skin."""
    lo = np.min([vertices(o).min(axis=0) for o in objects], axis=0)
    hi = np.max([vertices(o).max(axis=0) for o in objects], axis=0)
    xs = np.arange(lo[0] + 0.05, hi[0] - 0.05 + step, step)
    ys = np.arange(lo[1] + 0.05, hi[1] - 0.05 + step, step)
    seen = height_map(objects, xs, ys)
    z = smooth_map(seen, rounds)
    if fill:
        z = np.where(np.isfinite(z), np.maximum(z, fill), z)
    if soft_edge:
        inside = np.pad(np.isfinite(z), 1)
        depth = np.zeros(inside.shape)
        for _ in range(int(np.ceil(soft_edge / step)) + 1):
            depth += inside
            inside = inside & np.roll(inside, 1, 0) & np.roll(inside, -1, 0) & np.roll(inside, 1, 1) & np.roll(inside, -1, 1)
        z = floor + (z - floor) * np.clip(0.35 + 0.65 * (depth[1:-1, 1:-1] - 1) * step / soft_edge, 0.0, 1.0)
    gx, gy = np.meshgrid(xs, ys, indexing="ij")
    nu, nv = z.shape
    faces = grid_faces(nu, nv)
    faces = faces[np.isfinite(z.reshape(-1))[faces].all(axis=1)]
    verts = np.stack([gx, gy, np.nan_to_num(z)], -1).reshape(-1, 3)
    if core:
        top = core * np.nanmax(z)
        deep = verts[verts[:, 2] > top]
        solid(tag, np.vstack([deep * [1, 1, 0] + [0, 0, floor + 0.2], deep * [1, 1, 0] + [0, 0, 0.9 * top]]), None, ground, False, tag + "_core")
    count = len(verts)
    edges = np.stack([faces, np.roll(faces, -1, axis=1)], -1).reshape(-1, 2)
    key = np.sort(edges, axis=1)
    _, first, uses = np.unique(key[:, 0] * count + key[:, 1], return_index=True, return_counts=True)
    rim = edges[first[uses == 1]]
    low = verts.copy()
    low[:, 2] = np.minimum(floor, low[:, 2])
    walls = np.stack([rim[:, 1], rim[:, 0], rim[:, 0] + count, rim[:, 1] + count], -1)
    verts, faces = np.vstack([verts, low]), np.vstack([faces, walls])
    used = np.unique(faces)
    renumber = np.zeros(len(verts), int)
    renumber[used] = np.arange(len(used))
    off = np.abs(z - seen)
    with np.errstate(invalid="ignore"):
        slope = np.degrees(np.arctan(np.hypot(*np.gradient(z, step))))
    print(f"  solid {tag}: {len(faces) * 2} triangles, off by {np.nanmean(off):.2f} mean, {np.nanpercentile(off, 95):.2f} at 95%, "
          f"slope median {np.nanmedian(slope):.0f}")
    return solid(tag, verts[used], renumber[faces], ground, True, tag)


def skin_solid(objects, ground="Fabric", voxel=0.4, triangles=2000, rounds=2, tag="skin"):
    """Collision shape for hollow or overhanging things: closed parts melted into one skin, simplified."""
    copies = []
    for o in objects:
        c = o.copy()
        c.data = o.data.copy()
        bpy.context.scene.collection.objects.link(c)
        copies.append(c)
    body = tk.join("SolidWork", copies)
    body = remesh(body, voxel)
    if rounds:
        body = smooth_shape(body, 0.5, rounds)
    body = triangulate(body)
    ratio = triangles / max(1, len(body.data.polygons))
    if ratio < 1.0:
        body = tk.modify(body, "DECIMATE", ratio=ratio)
    verts, faces = vertices(body), face_indices(body)
    bpy.data.objects.remove(body)
    print(f"  solid {tag}: {len(faces)} triangles")
    return solid(tag, verts, faces, ground, True, tag)


def copy_solid(objects, ground="Fabric", triangles=1500, tag="skin"):
    """Collision shape for thin hollow things: the visible parts themselves with fewer triangles, so the inside
    stays open."""
    copies = []
    for o in objects:
        c = o.copy()
        c.data = o.data.copy()
        bpy.context.scene.collection.objects.link(c)
        copies.append(c)
    body = triangulate(weld(tk.join("SolidWork", copies), 0.01))
    ratio = triangles / max(1, len(body.data.polygons))
    if ratio < 1.0:
        body = tk.modify(body, "DECIMATE", ratio=ratio)
    verts, faces = vertices(body), face_indices(body)
    bpy.data.objects.remove(body)
    print(f"  solid {tag}: {len(faces)} triangles")
    return solid(tag, verts, faces, ground, True, tag)
