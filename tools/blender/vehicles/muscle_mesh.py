# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""From formula to finished mesh for the muscle shells: outlines on the body, cutters, trim, normals, levels.

`muscle_surface` has the formulas, `muscle_kit` the small parts. Here is what connects them to Blender.
"""

import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector, geometry

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
import toylib as tk  # noqa: E402

# ---------------------------------------------------------------------------------------------
# Objects from arrays


def mesh_object(name, points, faces, slots, face_slots=None):
    """`slots` is a list of (slot, colour) pairs, `face_slots` one index per face."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(np.asarray(points, float).tolist(), [], [tuple(int(i) for i in f) for f in faces])
    for slot in slots:
        slot = (slot, None) if isinstance(slot, str) else slot
        mesh.materials.append(tk.material(*slot))
    if face_slots is not None:
        mesh.polygons.foreach_set("material_index", np.asarray(face_slots, np.int32))
    if mesh.validate():
        print(f"note: {name} had faces that make no sense, removed")
    mesh.update()
    return tk.add_object(name, mesh)


def hollow(name, outer, inner, lining, in_cabin):
    """A painted casting with walls: a closed skin and, facing inwards, a second one inside it. Both are (points,
    quads). The inside is dark, but `lining` (slot, tint) where `in_cabin(x, y, z)` holds: behind tinted glass only
    a light lining shows that there is a cabin at all."""
    n = len(outer[0])
    cabin = in_cabin(*inner[0][inner[1]].mean(axis=1).T)
    return mesh_object(
        name, np.concatenate([outer[0], inner[0]]), np.concatenate([outer[1], inner[1][:, ::-1] + n]),
        ("BodyPaint", "InteriorDark", lining), np.concatenate([np.zeros(len(outer[1]), int), np.where(cabin, 2, 1)]),
    )


# ---------------------------------------------------------------------------------------------
# Outlines


def outline(points, radius=0.0, step=0.09, arc=0.03):
    """A closed polygon with rounded corners and evenly spaced points. `radius` is a number or one per
    corner."""
    pts = [np.asarray(p, float) for p in points]
    n = len(pts)
    radii = radius if isinstance(radius, (list, tuple)) else [radius] * n
    corners = []
    for i in range(n):
        corners.append(_corner(pts[i - 1], pts[i], pts[(i + 1) % n], radii[i], arc))
    out = []
    for i in range(n):
        out += corners[i]
        out += _between(corners[i][-1], corners[(i + 1) % n][0], step)
    return np.array(out)


def path(points, radius=0.0, step=0.09, arc=0.03, turn=0.35):
    """The same for an open polyline. `turn` is the largest angle between two pieces of a bend."""
    pts = [np.asarray(p, float) for p in points]
    radii = radius if isinstance(radius, (list, tuple)) else [radius] * len(pts)
    corners = [[pts[0]]]
    for i in range(1, len(pts) - 1):
        corners.append(_corner(pts[i - 1], pts[i], pts[i + 1], radii[i], arc, turn))
    corners.append([pts[-1]])
    out = []
    for i, c in enumerate(corners):
        out += c
        if i + 1 < len(corners):
            out += _between(c[-1], corners[i + 1][0], step)
    return np.array(out)


def _corner(a, b, c, r, arc, finest=0.35):
    """Points of the rounded corner at b."""
    d_in, d_out = b - a, c - b
    l_in, l_out = np.linalg.norm(d_in), np.linalg.norm(d_out)
    d_in, d_out = d_in / l_in, d_out / l_out
    turn = math.acos(float(np.clip(np.dot(d_in, d_out), -1, 1)))
    if r <= 0 or turn < 1e-3:
        return [b]
    reach = min(r * math.tan(turn / 2), 0.48 * l_in, 0.48 * l_out)
    r = reach / math.tan(turn / 2)
    side = d_out - d_in * np.dot(d_out, d_in)
    side = side / np.linalg.norm(side)
    start = b - d_in * reach
    centre = start + side * r
    # Tiny corners get by with two steps, the shading rounds them.
    count = max(2, math.ceil(turn * r / arc), math.ceil(turn / (finest if r > 0.045 else 0.8)))
    out = []
    for k in range(count + 1):
        t = turn * k / count
        out.append(centre - side * r * math.cos(t) + d_in * r * math.sin(t))
    return out


def _between(a, b, step):
    n = max(1, round(float(np.linalg.norm(b - a)) / step))
    return [a + (b - a) * k / n for k in range(1, n)]


def grown(points, amount):
    """A closed outline moved outwards by `amount` (negative: inwards)."""
    p = np.asarray(points, float)
    before, after = np.roll(p, 1, axis=0), np.roll(p, -1, axis=0)
    area = float((p[:, 0] * after[:, 1] - after[:, 0] * p[:, 1]).sum())
    sign = 1.0 if area > 0 else -1.0

    def out(d):
        n = np.stack([d[:, 1], -d[:, 0]], axis=1) * sign
        return n / np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None]

    a, b = out(p - before), out(after - p)
    m = a + b
    m /= np.maximum(np.linalg.norm(m, axis=1), 1e-9)[:, None]
    return p + m * amount / np.maximum((m * a).sum(1), 0.4)[:, None]


LOOK = {
    # From where an outline is drawn on the body: ray start, ray direction, axis index, 2D to 3D.
    "right": (np.array([-1.0, 0, 0]), 0, 4.0, lambda u, v, w: np.stack([w, u, v], 1)),
    "left": (np.array([1.0, 0, 0]), 0, -4.0, lambda u, v, w: np.stack([w, u, v], 1)),
    "front": (np.array([0, -1.0, 0]), 1, 7.0, lambda u, v, w: np.stack([u, w, v], 1)),
    "rear": (np.array([0, 1.0, 0]), 1, -7.0, lambda u, v, w: np.stack([u, w, v], 1)),
    "top": (np.array([0, 0, -1.0]), 2, 4.0, lambda u, v, w: np.stack([u, v, w], 1)),
}


def on_body(field, points2, look):
    """Points of a 2D drawing on the body. Sides are drawn in (y, z), front and rear in (x, z), top in (x, y)."""
    p = np.asarray(points2, float)
    direction, _, far, lift = LOOK[look]
    return field.hit(lift(p[:, 0], p[:, 1], np.full(len(p), far)), direction, abs(far) * 1.6)


class Edge:
    """A line drawn on the body, with the directions along it: `n` out of the paint, `b` sideways (for closed
    outlines: away from the enclosed area)."""

    def __init__(self, field, points2, look, closed=True):
        self.look, self.closed, self.field = look, closed, field
        self.p = on_body(field, points2, look)
        self.n = field.normal(self.p)
        if closed:
            t = np.roll(self.p, -1, axis=0) - np.roll(self.p, 1, axis=0)
        else:
            t = np.gradient(self.p, axis=0)
        self.t = t / np.linalg.norm(t, axis=1)[:, None]
        b = np.cross(self.t, self.n)
        self.b = b / np.linalg.norm(b, axis=1)[:, None]
        if closed:
            q = np.asarray(points2, float)
            r = grown(q, 0.01) - q
            lift = LOOK[look][3](r[:, 0], r[:, 1], np.zeros(len(r)))
            if (lift * self.b).sum() < 0:
                self.b = -self.b

    @classmethod
    def along(cls, field, points3):
        """An open line through points that already lie on the body."""
        self = cls.__new__(cls)
        self.look, self.closed, self.field = None, False, field
        self.p, self.n = points3, field.normal(points3)
        t = np.gradient(points3, axis=0)
        self.t = t / np.linalg.norm(t, axis=1)[:, None]
        b = np.cross(self.t, self.n)
        self.b = b / np.linalg.norm(b, axis=1)[:, None]
        return self

    def ring(self, sideways, out):
        return self.p + self.b * sideways + self.n * out

    def plane(self, ring, at):
        """The ring pushed along the viewing axis to the plane at coordinate `at`."""
        flat = ring.copy()
        flat[:, LOOK[self.look][1]] = at
        return flat


# ---------------------------------------------------------------------------------------------
# Cutters


def tunnel(name, rings, slot="BodyPaint", color=None):
    """A solid from closed rings, capped at both ends."""
    n = len(rings[0])
    faces = []
    for k in range(len(rings) - 1):
        a, b = k * n, (k + 1) * n
        faces += [(a + i, a + (i + 1) % n, b + (i + 1) % n, b + i) for i in range(n)]
    faces.append(tuple(range(n))[::-1])
    last = (len(rings) - 1) * n
    faces.append(tuple(last + i for i in range(n)))
    obj = mesh_object(name, np.concatenate(rings), faces, [(slot, color)])
    _face_out(obj)
    return obj


def _face_out(obj):
    import bmesh

    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(obj.data)
    bm.free()


# Quarter circle from the painted surface (nearly) down to the wall of a cut, for a bevel of 1.
_ROUND = [(0.293, -0.293), (0.076, -0.617), (0.0, -1.0)]


def hole_cutter(edge, to, far, bevel=0.018, inset=0.0, flare=0.02, slot="BodyPaint"):
    """Takes away what is inside the outline and leaves a rounded edge. `far` is a coordinate outside the body
    along the viewing axis, `to` the one where the hole ends."""
    e = flare
    top = edge.ring(inset + 0.293 * bevel + e, -0.293 * bevel + e)
    rings = [edge.plane(top, far), top]
    rings += [edge.ring(inset + b * bevel, n * bevel) for b, n in _ROUND]
    rings.append(edge.plane(rings[-1], to))
    return tunnel("Cutter", rings, slot)


def panel_cutter(edge, to, far, bevel=0.018, inset=0.0, flare=0.02, slot="BodyPaint"):
    """Keeps what is inside the outline (use with "INTERSECT") and rounds its edge."""
    e = flare
    top = edge.ring(-(inset + 0.293 * bevel + e), -0.293 * bevel + e)
    rings = [edge.plane(top, far), top]
    rings += [edge.ring(-(inset + b * bevel), n * bevel) for b, n in _ROUND]
    rings.append(edge.plane(rings[-1], to))
    return tunnel("Cutter", rings, slot)


def groove_cutter(edge, width=0.03, depth=0.045, bevel=0.012, slot="BodyPaint"):
    """A shut line that is only engraved."""
    h, e = width / 2, 0.02
    right = [(h + 0.293 * bevel + e, -0.293 * bevel + e)] + [(h + b * bevel, n * bevel) for b, n in _ROUND]
    right.append((h * 0.85, -depth))
    profile = right + [(-b, n) for b, n in reversed(right)]
    return sweep_edge("Cutter", edge, profile, slot)


def sweep_edge(name, edge, profile, slot, color=None):
    """A bar with the cross-section `profile` [(sideways, out), ...] along an edge."""
    rings = [edge.ring(b, n) for b, n in profile]
    m, n = len(profile), len(edge.p)
    points = np.concatenate(rings)
    faces = []
    for i in range(n if edge.closed else n - 1):
        j = (i + 1) % n
        for k in range(m):
            l = (k + 1) % m
            faces.append((k * n + i, k * n + j, l * n + j, l * n + i))
    if not edge.closed:
        faces.append(tuple(k * n for k in range(m)))
        faces.append(tuple(k * n + n - 1 for k in reversed(range(m))))
    obj = mesh_object(name, points, faces, [(slot, color)])
    _face_out(obj)
    return obj


def boolean(obj, cutters, operation="DIFFERENCE", solver="MANIFOLD"):
    """Applies cutters one after the other and removes them."""
    for cutter in cutters if isinstance(cutters, (list, tuple)) else [cutters]:
        name = obj.name
        obj = tk.modify(obj, "BOOLEAN", object=cutter, operation=operation, solver=solver)
        obj.name = name
        bpy.data.objects.remove(cutter)
    return obj


def duplicate(obj, name=None):
    new = obj.copy()
    new.data = obj.data.copy()
    new.name = name or obj.name
    bpy.context.scene.collection.objects.link(new)
    return new


def fill(outline2, spacing=0.12, lines=()):
    """Triangles inside a closed 2D outline: (points, triangles). The outline points come first, unchanged.
    `lines` are rows of points to lay along creases and bulges, so that no triangle runs across them."""
    ring = np.asarray(outline2, float)
    n = len(ring)
    lo, hi = ring.min(0), ring.max(0)
    counts = np.maximum(np.round((hi - lo) / spacing).astype(int), 1)
    us = np.linspace(lo[0], hi[0], counts[0] + 1)
    vs = np.linspace(lo[1], hi[1], counts[1] + 1)
    uu, vv = np.meshgrid(us, vs, indexing="ij")
    grid = np.stack([uu.ravel(), vv.ravel()], axis=1)
    nearest = np.min(np.linalg.norm(grid[:, None] - ring[None], axis=2), axis=1)
    grid = grid[nearest > spacing * 0.45]
    if len(lines):
        rows = np.concatenate(lines)
        rows = rows[np.min(np.linalg.norm(rows[:, None] - ring[None], axis=2), axis=1) > 0.02]
        grid = grid[np.min(np.linalg.norm(grid[:, None] - rows[None], axis=2), axis=1) > spacing * 0.5]
        grid = np.concatenate([rows, grid])
    everything = np.concatenate([ring, grid])
    edges = [(i, (i + 1) % n) for i in range(n)]
    out = geometry.delaunay_2d_cdt([Vector(p) for p in everything], edges, [], 1, 1e-6)
    points = np.array([tuple(p) for p in out[0]])
    triangles = np.array([tuple(f) for f in out[2]])
    a, b, c = (points[triangles[:, k]] for k in range(3))
    area = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
    triangles[area < 0] = triangles[area < 0][:, ::-1]
    # Grid points outside the outline come back unused.
    used = np.zeros(len(points), bool)
    used[:n] = True
    used[triangles] = True
    index = np.cumsum(used) - 1
    return points[used], index[triangles]


# ---------------------------------------------------------------------------------------------
# Normals


def corner_normals(mesh):
    out = np.empty(len(mesh.loops) * 3, np.float32)
    mesh.corner_normals.foreach_get("vector", out)
    return out.reshape(-1, 3).astype(float)


def polygon_arrays(mesh):
    n = len(mesh.polygons)
    start, total = np.empty(n, np.int32), np.empty(n, np.int32)
    centre, normal = np.empty(n * 3, np.float32), np.empty(n * 3, np.float32)
    slot = np.empty(n, np.int32)
    mesh.polygons.foreach_get("loop_start", start)
    mesh.polygons.foreach_get("loop_total", total)
    mesh.polygons.foreach_get("center", centre)
    mesh.polygons.foreach_get("normal", normal)
    mesh.polygons.foreach_get("material_index", slot)
    vertex = np.empty(len(mesh.loops), np.int32)
    mesh.loops.foreach_get("vertex_index", vertex)
    return start, total, centre.reshape(-1, 3).astype(float), normal.reshape(-1, 3).astype(float), slot, vertex


def vertex_array(mesh):
    out = np.empty(len(mesh.vertices) * 3, np.float32)
    mesh.vertices.foreach_get("co", out)
    return out.reshape(-1, 3).astype(float)


def shade_smooth(mesh, angle):
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
    mesh.set_sharp_from_angle(angle=math.radians(angle))
    mesh.update()


def painted_normals(mesh, field, angle=40, slot=0, loose=1.0):
    """Corner normals of a cut body: from the formula on the painted skin, by angle everywhere else. Rounded
    edges start with the normal of the paint, so that light rolls over them. `loose` allows for coarse meshes
    that leave the formula a little."""
    shade_smooth(mesh, angle)
    normals = corner_normals(mesh)
    start, total, centre, face_n, slots, vertex = polygon_arrays(mesh)
    points = vertex_array(mesh)
    face_of = np.repeat(np.arange(len(start)), total)
    candidates = np.nonzero(slots == slot)[0]
    at = centre[candidates]
    near = np.abs(field.distance(at)) < 0.012 * loose
    flat = (field.normal(at) * face_n[candidates]).sum(1) > 1.0 - 0.03 * loose
    skin = np.zeros(len(start), bool)
    skin[candidates[near & flat]] = True
    on_skin = np.zeros(len(points), bool)
    on_skin[vertex[skin[face_of]]] = True
    index = np.nonzero(on_skin)[0]
    true = np.zeros_like(points)
    true[index] = field.normal(points[index])
    here = on_skin[vertex] & (slots[face_of] == slot)
    agree = (true[vertex] * face_n[face_of]).sum(1) > 0.6
    use = here & (skin[face_of] | agree)
    normals[use] = true[vertex[use]]
    return normals


def weighted_normals(obj, angle):
    """Corner normals of small parts: big faces win, sharp edges stay."""
    shade_smooth(obj.data, angle)
    mod = obj.modifiers.new("Weighted", "WEIGHTED_NORMAL")
    mod.keep_sharp = True
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    evaluated = obj.evaluated_get(graph)
    normals = corner_normals(evaluated.data)
    obj.modifiers.remove(mod)
    return normals


def fuse(name, pieces, origin=(0, 0, 0)):
    """Joins meshes that bring their own corner normals: `pieces` is a list of (mesh, normals). The object's
    origin is put at `origin`."""
    slots, points, vertices, starts, totals, indices, normals = [], [], [], [], [], [], []
    n_points = n_loops = 0
    for mesh, corner in pieces:
        start, total, _, _, slot, vertex = polygon_arrays(mesh)
        remap = []
        for m in mesh.materials:
            if m not in slots:
                slots.append(m)
            remap.append(slots.index(m))
        points.append(vertex_array(mesh))
        vertices.append(vertex + n_points)
        starts.append(start + n_loops)
        totals.append(total)
        indices.append(np.array(remap, np.int32)[slot])
        normals.append(corner)
        n_points += len(mesh.vertices)
        n_loops += len(mesh.loops)
    mesh = bpy.data.meshes.new(name)
    placed = np.concatenate(points)
    co = placed - np.asarray(origin, float)
    mesh.vertices.add(n_points)
    mesh.vertices.foreach_set("co", co.astype(np.float32).ravel())
    mesh.loops.add(n_loops)
    mesh.loops.foreach_set("vertex_index", np.concatenate(vertices).astype(np.int32))
    mesh.polygons.add(sum(len(s) for s in starts))
    mesh.polygons.foreach_set("loop_start", np.concatenate(starts).astype(np.int32))
    for m in slots:
        mesh.materials.append(m)
    mesh.polygons.foreach_set("material_index", np.concatenate(indices))
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
    mesh.update(calc_edges=True)
    corner = np.concatenate(normals)
    corner /= np.maximum(np.linalg.norm(corner, axis=1), 1e-9)[:, None]
    _box_uvs(mesh, placed)
    mesh.normals_split_custom_set(corner.astype(np.float32))
    obj = tk.add_object(name, mesh)
    obj.location = Vector(origin)
    return obj


def _box_uvs(mesh, points):
    """Box-projected UVs, one unit per centimetre, from the position on the whole car: patterns run on
    across panel gaps."""
    start, total, _, face_n, _, vertex = polygon_arrays(mesh)
    face_of = np.repeat(np.arange(len(start)), total)
    axis = np.abs(face_n).argmax(1)[face_of]
    p = points[vertex]
    uv = np.where((axis == 0)[:, None], p[:, [1, 2]], np.where((axis == 1)[:, None], p[:, [0, 2]], p[:, [0, 1]]))
    layer = mesh.uv_layers.new(name="UVMap")
    layer.data.foreach_set("uv", uv.astype(np.float32).ravel())


# ---------------------------------------------------------------------------------------------
# Finished nodes with levels of detail


def triangle_count(mesh):
    total = np.empty(len(mesh.polygons), np.int32)
    mesh.polygons.foreach_get("loop_total", total)
    return int((total - 2).sum())


def simplified(obj, ratio):
    """A copy with about `ratio` of the triangles."""
    copy = duplicate(obj, obj.name + "_simple")
    if ratio >= 0.999:
        return copy
    out = tk.modify(copy, "DECIMATE", ratio=ratio, use_collapse_triangulate=True)
    out.data.validate()
    return out


class Node:
    """One node of the model: painted sheets with their formula, plus a `Group` of small parts."""

    def __init__(self, name, origin=(0, 0, 0)):
        import muscle_kit

        self.name, self.origin = name, origin
        self.skins, self.parts = [], muscle_kit.Group()
        self.end = None  # lower eye of a strut, becomes the child empty `<name>_End`

    def take(self, obj):
        """Moves a finished Blender mesh (swept trim) over to the small parts."""
        import muscle_kit

        slot, _, color = obj.data.materials[0].name.split(".")[0].partition("#")
        piece = muscle_kit.Piece(vertex_array(obj.data), [tuple(p.vertices) for p in obj.data.polygons])
        self.parts.add(piece, slot, f"#{color}" if color else None)
        bpy.data.objects.remove(obj)

    def finish(self, shares=(1.0, 0.42, 0.16, 0.05), angle=35):
        """Makes `<name>_LOD0` to `_LOD3`. Small parts vanish first, the outline of the paint stays longest."""
        full = sum(triangle_count(o.data) for o, _ in self.skins)
        whole = self.parts.build("Details", 0)
        everything = full + (triangle_count(whole.data) if whole else 0)
        if whole:
            bpy.data.objects.remove(whole)
        made = []
        for level, share in enumerate(shares):
            pieces, used = [], 0
            for obj, field in self.skins:
                own = min(1.0, share * (1.0, 1.25, 1.5, 1.8)[level])
                copy = simplified(obj, own)
                used += triangle_count(copy.data)
                pieces.append((copy, painted_normals(copy.data, field, loose=(1, 2.5, 5, 9)[level])))
            details = self.parts.build("Details", level)
            if details:
                goal = max(60, everything * share - used)
                now = triangle_count(details.data)
                if level and now > goal:
                    simple = simplified(details, goal / now)
                    bpy.data.objects.remove(details)
                    details = simple
                pieces.append((details, weighted_normals(details, angle)))
            made.append(fuse(f"{self.name}_LOD{level}", [(o.data, n) for o, n in pieces], self.origin))
            for obj, _ in pieces:
                bpy.data.objects.remove(obj)
        for obj, _ in self.skins:
            bpy.data.objects.remove(obj)
        if self.end is not None:
            tk.socket(f"{self.name}_End", np.asarray(self.end) - np.asarray(self.origin), parent=made[0])
        print(f"{self.name}: " + ", ".join(str(triangle_count(o.data)) for o in made))
        return made
