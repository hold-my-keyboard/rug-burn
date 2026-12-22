# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The team's toy driver (`vehicles/driver.py`) as pieces of this kit, with lighter ones for the coarse levels."""

import math

import bpy
import numpy as np

import driver

from .curve import Q, unit
from .piece import Group, Piece

# Share of the triangles that is left per level. Far away only the body and the helmet are kept.
KEEP = (1.0, 0.45, 0.2, 0.1)


def person(**where):
    """The arguments are those of `driver.figure`: hip, hands, feet, grip, size, lean, turn, nod and the colours."""
    out = Group()
    for k, (slot, points, faces) in enumerate(driver.figure(**where)):
        kind, _, color = slot.partition("#")
        points, faces = np.array(points, float), _corners(faces)
        if Q.level:
            points, faces = _lighter(points, faces, KEEP[Q.level])
        part = _shaded(points, faces, 35 if Q.level == 0 else 60).paint(kind, f"#{color}" if color else None)
        # The figure starts with the overalls and the helmet.
        out.append(part.upto(3) if k < 2 else part)
    return out


def _corners(faces):
    """Triangles and quads as rows of four; faces with more corners become fans."""
    rows = []
    for f in faces:
        rows += [tuple(f) + (-1,) * (4 - len(f))] if len(f) <= 4 else [(f[0], f[i], f[i + 1], -1) for i in range(1, len(f) - 1)]
    return np.array(rows, int)


def _lighter(points, faces, ratio):
    mesh = bpy.data.meshes.new("Lighter")
    mesh.from_pydata(points.tolist(), [], [tuple(int(i) for i in f if i >= 0) for f in faces])
    obj = bpy.data.objects.new("Lighter", mesh)
    bpy.context.scene.collection.objects.link(obj)
    obj.modifiers.new("Decimate", "DECIMATE").ratio = ratio
    graph = bpy.context.evaluated_depsgraph_get()
    done = obj.evaluated_get(graph).data
    points = np.array([v.co[:] for v in done.vertices])
    faces = _corners([tuple(p.vertices) for p in done.polygons])
    bpy.data.objects.remove(obj)
    bpy.data.meshes.remove(mesh)
    return points, faces


def _shaded(points, faces, angle):
    """Smooth normals across every edge that bends less than `angle`."""
    p = points[np.where(faces >= 0, faces, faces[:, :1])]
    normal = np.cross(p[:, 2] - p[:, 0], p[:, 3] - p[:, 1])
    tri = faces[:, 3] < 0
    normal[tri] = np.cross(p[tri, 1] - p[tri, 0], p[tri, 2] - p[tri, 0])
    flat, limit = unit(normal), math.cos(math.radians(angle))
    around = {}
    for i, f in enumerate(faces):
        for k in f[f >= 0]:
            around.setdefault(int(k), []).append(i)
    corner = np.zeros((len(faces), 4, 3))
    for i, f in enumerate(faces):
        for j, k in enumerate(f):
            if k >= 0:
                near = np.array(around[int(k)])
                corner[i, j] = normal[near[flat[near] @ flat[i] > limit]].sum(0)
    return Piece(points, faces, unit(corner))


__all__ = ["person"]
