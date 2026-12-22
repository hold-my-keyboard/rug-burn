# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Things sewn, glued or printed on: flat pieces of cloth and the way they follow what is below."""

import math

import bmesh
import bpy
import numpy as np
from mathutils import Vector

from softshape import displace, listed, move, tk, set_vertices, vertices, vnoise, weld
from softsolid import search_trees


def project(obj, targets, origin, right, up, lift=0.0):
    """Lays a flat object (made in the XY plane, Z = away from the cloth) on a surface: it is held up in front
    of it with its X along `right` and its Y along `up` around `origin`, then pressed on."""
    origin, right, up = (np.asarray(v, float) for v in (origin, right, up))
    right = right / np.linalg.norm(right)
    out = np.cross(right, up)
    out /= np.linalg.norm(out)
    up = np.cross(out, right)
    trees = search_trees(listed(targets))
    v = vertices(obj)
    flat = origin + v[:, :1] * right + v[:, 1:2] * up
    result, missed = flat.copy(), 0
    for k, p in enumerate(flat):
        best = None
        for tree in trees:
            hit, normal, _, distance = tree.ray_cast(Vector(p + out * 60.0), Vector(-out))
            if hit is not None and (best is None or distance < best[0]):
                best = (distance, np.array(hit), np.array(normal))
        if best is None:  # past the edge: the closest place on the surface
            missed += 1
            best = min(((n[3], np.array(n[0]), np.array(n[1])) for n in (tree.find_nearest(Vector(p)) for tree in trees)), key=lambda n: n[0])
        normal = best[2] if best[2] @ out > 0 else -best[2]
        result[k] = best[1] + normal * (v[k, 2] + lift)
    if missed > 0.15 * len(flat):
        print(f"  {obj.name}: {missed} of {len(flat)} points hang over the edge")
    return set_vertices(obj, result)


def flat_shape(name, outline, thick, slot, color=None, holes=(), edge=0.6):
    """A flat piece of felt with a soft edge: closed (x, y) `outline`, lying on z = 0. Fine enough
    (`edge` cm) to follow a curved surface."""
    curve = bpy.data.curves.new(name, "CURVE")
    curve.dimensions, curve.fill_mode = "2D", "BOTH"
    for loop in [outline, *holes]:
        loop = np.asarray(loop, float)
        line = curve.splines.new("POLY")
        line.points.add(len(loop) - 1)
        for point, (x, y) in zip(line.points, loop):
            point.co = (x, y, 0.0, 1.0)
        line.use_cyclic_u = True
    curve.extrude = thick / 2
    obj = bpy.data.objects.new(name, curve)
    bpy.context.scene.collection.objects.link(obj)
    obj = weld(tk.to_mesh(obj), 1e-4)
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    for _ in range(6):
        long_ = [e for e in bm.edges if e.calc_length() > 1.5 * edge]
        if not long_:
            break
        bmesh.ops.subdivide_edges(bm, edges=long_, cuts=1)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.validate()
    move(obj, [0.0, 0.0, thick / 2])
    tk.uv_cm(obj)
    return tk.paint(obj, slot, color)


def star(points, outer, inner, turn_=0.0):
    a = np.linspace(0, 2 * np.pi, 2 * points, endpoint=False) + np.pi / 2 + math.radians(turn_)
    r = np.where(np.arange(2 * points) % 2 == 0, outer, inner)
    return np.stack([r * np.cos(a), r * np.sin(a)], -1)


def crescent(radius, bite=0.72, shift=0.52, count=22):
    """A moon: a circle without another circle."""
    meet = math.acos(max(-1.0, min(1.0, (1 + shift**2 - bite**2) / (2 * shift))))
    outer = np.linspace(meet, 2 * np.pi - meet, count)
    inner_meet = math.acos(max(-1.0, min(1.0, (bite**2 + shift**2 - 1) / (2 * bite * shift))))
    inner = np.linspace(np.pi + inner_meet, np.pi - inner_meet, count)[1:-1]
    a = np.stack([np.cos(outer), np.sin(outer)], -1)
    b = np.stack([shift + bite * np.cos(inner), bite * np.sin(inner)], -1)
    return np.vstack([a, b]) * radius


def disc(radius, count=20, stretch=1.0):
    a = np.linspace(0, 2 * np.pi, count, endpoint=False)
    return np.stack([radius * np.cos(a), radius * stretch * np.sin(a)], -1)


def ruffle(obj, size=0.6, amount=0.12, seed=1):
    """Loose pile: fleece, terry loops, plush. Moves the surface along its normals in small clumps."""
    def func(v, n):
        clumps = 1.0 - np.abs(vnoise(v / size, seed)) * 1.6
        fine = vnoise(v / (size * 0.45) + 7.3, seed + 5)
        return v + n * (amount * (clumps + 0.5 * fine))[:, None]
    return displace(obj, func)


def cast(targets, points, inwards):
    """Where rays from `points` along `inwards` (one direction, or one per point) meet the targets first.
    Returns (positions, outward normals); points that miss stay where they are."""
    trees = search_trees(listed(targets))
    points = np.asarray(points, float)
    inwards = np.broadcast_to(np.asarray(inwards, float), points.shape)
    out_p, out_n = points.copy(), -inwards / np.linalg.norm(inwards, axis=1, keepdims=True)
    for k, (p, d) in enumerate(zip(points, inwards)):
        best = None
        for tree in trees:
            hit, normal, _, distance = tree.ray_cast(Vector(p), Vector(d))
            if hit is not None and (best is None or distance < best):
                best = distance
                n = np.array(normal)
                out_p[k], out_n[k] = np.array(hit), n if n @ d < 0 else -n
    return out_p, out_n
