# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Sheet metal for the Big Rig shells: smooth surfaces with thickness, openings, shut lines and trims.

A `Skin` is a grid of points that describes a panel without any holes. From it come
  * the shell itself (`Skin.shell`): a closed solid with an outer and an inner side,
  * lines that lie on the panel (`Skin.trace`), for grooves, gaskets, chrome strips and rivets,
  * the shading: after all the cutting, `finish` gives every corner that still lies on the panel the
    normal of the uncut surface, so reflections run across doors and windows without a ripple.
"""

import math

import bpy
import numpy as np
import toylib as tk
from bigrig_kit import Bag, evenly, needed, resample
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.interpolate import poly_3d_calc

# Edges flatter than this are shaded round. Chamfers are 45 degrees, hexagon heads 60.
SMOOTH_ANGLE = 50


class Skin:
    """`rings` are lines of equal length, one after the other. `closed`: the lines are loops.
    `cap` closes the last loop. `inside` is a point behind the surface: normals look away from it."""

    def __init__(self, rings, closed=True, cap=False, inside=(0, 0, 0)):
        n = len(rings[0])
        self.verts = [Vector(p) for ring in rings for p in ring]
        self.faces = []
        for i in range(len(rings) - 1):
            for k in range(n if closed else n - 1):
                k2 = (k + 1) % n
                self.faces.append((i * n + k, i * n + k2, (i + 1) * n + k2, (i + 1) * n + k))
        if cap:
            self.faces.append(tuple(range((len(rings) - 1) * n, len(rings) * n)))
        c = Vector(inside)
        score = 0.0
        for f in self.faces:
            q = (self.verts[f[1]] - self.verts[f[0]]).cross(self.verts[f[2]] - self.verts[f[0]])
            score += q.dot(self.verts[f[0]] - c)
        if score < 0:
            self.faces = [f[::-1] for f in self.faces]
        self.normals = self._vertex_normals()
        self.tris = [(f[0], f[i], f[i + 1]) for f in self.faces for i in range(1, len(f) - 1)]
        self.bvh = BVHTree.FromPolygons(self.verts, self.tris)

    def _vertex_normals(self):
        total = [Vector((0, 0, 0)) for _ in self.verts]
        for f in self.faces:
            n = len(f)
            q = Vector((0, 0, 0))
            for i in range(1, n - 1):
                q += (self.verts[f[i]] - self.verts[f[0]]).cross(self.verts[f[i + 1]] - self.verts[f[0]])
            if q.length < 1e-12:
                continue
            q.normalize()
            for i in range(n):
                a = self.verts[f[i - 1]] - self.verts[f[i]]
                b = self.verts[f[(i + 1) % n]] - self.verts[f[i]]
                if a.length > 1e-9 and b.length > 1e-9:
                    total[f[i]] += q * a.angle(b)
        return [t.normalized() if t.length > 1e-9 else Vector((0, 0, 1)) for t in total]

    def _normal(self, index, at):
        tri = self.tris[index]
        w = poly_3d_calc([self.verts[k] for k in tri], at)
        n = self.normals[tri[0]] * w[0] + self.normals[tri[1]] * w[1] + self.normals[tri[2]] * w[2]
        return n.normalized()

    def near(self, p):
        """(closest point, normal there, distance)."""
        at, _, index, distance = self.bvh.find_nearest(Vector(p))
        return at, self._normal(index, at), distance

    def cast(self, origin, direction):
        """(point, normal) where a ray meets the surface, or None."""
        at, _, index, _ = self.bvh.ray_cast(Vector(origin), Vector(direction).normalized())
        return None if at is None else (at, self._normal(index, at))

    def trace(self, points, direction, step=0.0, closed=False):
        """Projects a line along `direction` onto the surface: (points, normals). Points that miss are
        taken to the nearest place on the surface."""
        if step:
            points = resample(points, step, closed)
        d = Vector(direction).normalized()
        out, normals = [], []
        for p in points:
            hit = self.cast(Vector(p) - d * 4.0, d) or self.near(p)[:2]
            out.append(hit[0])
            normals.append(hit[1])
        return thin(out, normals, closed)

    def shell(self, name, thickness, slot="BodyPaint", lining=None):
        """A closed solid: the surface, its copy `thickness` further in, and the rim between them."""
        n = len(self.verts)
        verts = list(self.verts) + [p - q * thickness for p, q in zip(self.verts, self.normals)]
        faces, mats = list(self.faces), [0] * len(self.faces)
        faces += [tuple(k + n for k in f[::-1]) for f in self.faces]
        mats += [1 if lining else 0] * len(self.faces)
        used = {}
        for f in self.faces:
            for a, b in zip(f, f[1:] + f[:1]):
                used[(a, b)] = True
        for a, b in used:
            if (b, a) not in used:
                faces.append((b, a, a + n, b + n))
                mats.append(0)
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata([tuple(v) for v in verts], [], faces)
        for s in [slot] + ([lining] if lining else []):
            kind, _, color = s.partition("#")
            mesh.materials.append(tk.material(kind, "#" + color if color else None))
        mesh.polygons.foreach_set("material_index", mats)
        mesh.update()
        return tk.add_object(name, mesh)


def thin(points, normals, closed=False, off=0.002):
    """Leaves out the points of a traced line that matter neither for the line nor for the lie of the
    surface along it. Tips of short pins on the surface stand for the latter."""
    if len(points) < 4:
        return points, normals
    order = needed([points, [p + n * 0.06 for p, n in zip(points, normals)]], off, closed)
    return [points[i] for i in order], [normals[i] for i in order]


def relax(obj, outside=1.3, inside=12.0):
    """Joins faces of a panel that are flat to within `outside` degrees; those of its lining may be coarser.
    The corners stay on the skin, so the shading does not change (see `_shade`)."""
    import bmesh

    bm = bmesh.new()
    bm.from_mesh(obj.data)
    for index, angle in ((0, outside), (1, inside)):
        edges = [e for e in bm.edges if len(e.link_faces) == 2 and all(f.material_index == index for f in e.link_faces)]
        verts = {v for e in edges for v in e.verts if all(f.material_index == index for f in v.link_faces)}
        if edges:
            bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(angle), verts=list(verts), edges=edges, delimit={"MATERIAL"})
    bm.to_mesh(obj.data)
    bm.free()
    return obj


# ---------------------------------------------------------------------------------------------
# Cutting


def volume(obj):
    import bmesh

    bm = bmesh.new()
    bm.from_mesh(obj.data)
    out = bm.calc_volume(signed=True)
    bm.free()
    return out


def boolean(obj, bag, operation="DIFFERENCE"):
    """Cuts everything in a bag out of an object. New faces take the material of the bag's slot."""
    tool = bag.build("cutter")
    bpy.context.view_layer.update()
    mod = obj.modifiers.new("Cut", "BOOLEAN")
    mod.object, mod.operation, mod.solver = tool, operation, "EXACT"
    mod.material_mode = "TRANSFER"
    mod.use_self = True  # cutters may overlap each other
    before = volume(obj)
    obj = tk.to_mesh(obj)
    after = volume(obj)
    if operation == "DIFFERENCE" and not 0.3 * before < after < before - 1e-6:
        raise RuntimeError(f"cutting {obj.name} failed: volume {before:.3f} before, {after:.3f} after")
    bpy.data.objects.remove(tool)
    return obj


def groove_profile(width=0.03, depth=0.045, lip=0.014):
    """Cross-section of a shut line: a slot with chamfered edges that catch the light."""
    w = width / 2
    return [(-w - lip - 0.03, 0.03), (w + lip + 0.03, 0.03), (w, -lip), (w, -depth), (-w, -depth), (-w, -lip)]


def add_groove(bag, points, normals, closed=True, slot="BodyPaint", width=0.03, depth=0.045, lip=0.014):
    """Adds a cutter for a shut line along a traced line."""
    bag.sweep(slot, groove_profile(width, depth, lip), points, normals, closed)


def beyond(points, normals, d=0.1):
    """Extends an open traced line straight on at both ends, so that a groove cuts through the edges."""
    a, b = points[0], points[-1]
    first, last = (a - points[1]).normalized(), (b - points[-2]).normalized()
    return [a + first * d] + points + [b + last * d], [normals[0]] + normals + [normals[-1]]


def add_hole(bag, points, direction, outside=0.12, inside=0.25, slot="BodyPaint"):
    """Adds a cutter that punches a traced closed line through a panel along `direction` (into the car)."""
    d = Vector(direction).normalized()
    pts = [Vector(p) for p in points]
    bag.loft(slot, [[p - d * outside for p in pts], [p + d * inside for p in pts]])


# ---------------------------------------------------------------------------------------------
# Things that follow a surface

GASKET = [(-0.032, -0.03), (0.032, -0.03), (0.032, 0.01), (0.02, 0.024), (-0.02, 0.024), (-0.032, 0.01)]
BEAD = [(-0.032, -0.02), (0.032, -0.02), (0.032, 0.008), (0.018, 0.026), (-0.018, 0.026), (-0.032, 0.008)]


def strip(width, height, sink=0.02):
    """Cross-section of a trim strip with a rounded back."""
    w = width / 2
    return [(-w, -sink), (w, -sink), (w, height * 0.35), (w * 0.62, height), (-w * 0.62, height), (-w, height * 0.35)]


def rivet_line(bag, slot, points, normals, step=0.22, closed=False, r=0.042, h=0.034, sides=6):
    """Rivets at even distances along a traced line."""
    pts = [Vector(p) for p in points]
    nn = [Vector(n) for n in normals]
    if closed:
        pts, nn = pts + [pts[0]], nn + [nn[0]]
    for i, t in evenly(pts, step):
        if closed and i == len(pts) - 1:
            continue
        bag.rivet(slot, pts[i].lerp(pts[i + 1], t), nn[i].lerp(nn[i + 1], t), r, h, sides)


def glass(bag, skin, outline, direction, depth=0.045, thick=0.04, crown=0.0, slot="WindowTint", levels=(1.0, 0.66, 0.3)):
    """A pane that fills a traced outline, `depth` behind the surface and following its curve."""
    d = Vector(direction).normalized()
    pts = [Vector(p) for p in outline]
    center = sum(pts, Vector((0, 0, 0))) / len(pts)
    front, back = [], []
    for s in levels:
        ring = []
        for p in pts:
            q = center.lerp(p, s)
            hit = skin.cast(q - d * 4.0, d) or skin.near(q)[:2]
            ring.append(hit[0] - hit[1] * (depth - crown * (1 - s * s)))
            if s == levels[0]:
                back.append(ring[-1] - hit[1] * thick)
        front.append(ring)
    bag.loft(slot, [back] + front, caps=True)


# ---------------------------------------------------------------------------------------------
# Finishing


def _islands(faces, count):
    """Number of the connected piece every face belongs to."""
    root = list(range(count))

    def find(i):
        while root[i] != i:
            root[i] = root[root[i]]
            i = root[i]
        return i

    for f in faces:
        a = find(f[0])
        for k in f[1:]:
            root[find(k)] = a
    return [find(f[0]) for f in faces]


def _drop_small(mesh, size):
    """Removes loose pieces whose second-longest side is shorter than `size`: rivets, bolts, thin wires.
    Lamps shine further and long stripes catch the eye, so they stay twice as long. Letters go all
    together: no half words."""
    if size <= 0:
        return
    fine = [False] * len(mesh.polygons)
    mesh.attributes["fine"].data.foreach_get("value", fine)
    faces = [tuple(p.vertices) for p in mesh.polygons]
    ids = _islands(faces, len(mesh.vertices))
    co = np.empty(len(mesh.vertices) * 3)
    mesh.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    lens = [m.name.find("Lens") >= 0 for m in mesh.materials]
    glows = {i for i, p in zip(ids, mesh.polygons) if lens[p.material_index]}
    points = {}
    for f, i in zip(faces, ids):
        points.setdefault(i, set()).update(f)
    small = set()
    for i, vs in points.items():
        _, second, longest = np.sort(np.ptp(co[list(vs)], axis=0))
        if second < size * (0.5 if i in glows or longest > size * 6 else 1.0):
            small.add(i)
    if len(small) < len(points):
        import bmesh

        bm = bmesh.new()
        bm.from_mesh(mesh)
        bm.faces.ensure_lookup_table()
        bmesh.ops.delete(bm, geom=[bm.faces[k] for k, i in enumerate(ids) if i in small or fine[k]], context="FACES")
        bm.to_mesh(mesh)
        bm.free()


def _spare_lamps(obj, mod):
    """Keeps the bright discs of the lamps round: at close range the eye goes to them first."""
    mesh = obj.data
    lens = [m.name.find("Lens") >= 0 for m in mesh.materials]
    bright = {k for p in mesh.polygons if lens[p.material_index] for k in p.vertices}
    group = obj.vertex_groups.new(name="free")
    group.add([k for k in range(len(mesh.vertices)) if k not in bright], 1.0, "REPLACE")
    mod.vertex_group, mod.vertex_group_factor = "free", 1.0


def _shade(obj, skins, tolerance):
    """Crisp edges, round chamfers, and on panels the normals of the uncut surface."""
    mesh = obj.data
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    mesh.set_sharp_from_angle(angle=math.radians(SMOOTH_ANGLE))
    mod = obj.modifiers.new("Weighted", "WEIGHTED_NORMAL")
    mod.keep_sharp = True
    bpy.context.view_layer.update()
    seen = obj.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    count = len(mesh.loops)
    normals = np.empty(count * 3, dtype=np.float64)
    seen.corner_normals.foreach_get("vector", normals)
    normals = normals.reshape(-1, 3)
    obj.modifiers.remove(mod)
    stored = mesh.attributes.get("skin_normal")
    if stored:
        known = np.empty(count * 3, dtype=np.float32)
        stored.data.foreach_get("vector", known)
        known = known.reshape(-1, 3)
        have = np.abs(known).sum(axis=1) > 0.5
        normals[have] = known[have]
        mesh.attributes.remove(stored)
    if skins:
        for poly in mesh.polygons:
            for skin in skins:
                found = []
                for k in poly.loop_indices:
                    at, n, distance = skin.near(mesh.vertices[mesh.loops[k].vertex_index].co)
                    if distance > tolerance or n.dot(poly.normal) < 0.8:
                        break
                    found.append((k, n))
                else:
                    for k, n in found:
                        normals[k] = n
                    break
    mesh.normals_split_custom_set(normals.tolist())


def finish(bag, name, at=None, skins=(), ratios=(1.0, 0.42, 0.16, 0.05), drop=(0.0, 0.0, 0.13, 0.3), least=(0, 400, 200, 100)):
    """Turns a bag into `<name>_LOD0` to `_LOD3`. `at` is the origin; without it the middle of the box.

    Simpler levels first lose the pieces that are too small to see at their distance, then triangles,
    but small nodes keep at least `least` of them.
    """
    obj = bag.build(name)
    if at is None:
        lo = [min(c[i] for c in obj.bound_box) for i in range(3)]
        hi = [max(c[i] for c in obj.bound_box) for i in range(3)]
        at = [(a + b) / 2 for a, b in zip(lo, hi)]
    skins = list(skins)
    out = []
    full = sum(len(p.vertices) - 2 for p in obj.data.polygons)
    for level, (ratio, size) in enumerate(zip(ratios, drop)):
        copy = obj if level == len(ratios) - 1 else tk.add_object(name, obj.data.copy())
        copy.name = f"{name}_LOD{level}"
        _drop_small(copy.data, size)
        if ratio < 1.0:
            now = sum(len(p.vertices) - 2 for p in copy.data.polygons)
            mod = copy.modifiers.new("Decimate", "DECIMATE")
            mod.ratio = min(1.0, max(ratio * full, least[level]) / max(now, 1))
            if level == 1:
                _spare_lamps(copy, mod)
            stored = copy.data.attributes.get("skin_normal")
            if stored:
                copy.data.attributes.remove(stored)
            copy = tk.to_mesh(copy)
            copy.name = f"{name}_LOD{level}"
            copy.data.validate()  # collapsing can leave doubled faces behind
        copy.data.attributes.remove(copy.data.attributes["fine"])
        _shade(copy, skins, 0.004 if level == 0 else 0.03)
        tk.pivot(copy, at)
        out.append(copy)
    print(f"  {name:<20} {full:>7} triangles")
    return out


def report(pieces):
    """Prints where the triangles go, heaviest first."""
    order = sorted(pieces.items(), key=lambda kv: -kv[1].triangles())
    print("  pieces: " + ", ".join(f"{name} {bag.triangles()}" for name, bag in order))


def triangles():
    """Triangles at level 0 of everything in the scene."""
    return sum(
        len(p.vertices) - 2 for o in bpy.context.scene.objects if o.type == "MESH" and o.name.endswith("_LOD0") for p in o.data.polygons
    )


def child(obj_levels, parent_levels):
    """Hangs all levels of one node below an empty or object without moving them."""
    bpy.context.view_layer.update()
    for obj in obj_levels:
        obj.parent = parent_levels
        obj.matrix_parent_inverse = parent_levels.matrix_world.inverted()


# ---------------------------------------------------------------------------------------------
# Previews


def preview_wheels(wheels):
    """Plain tyres for the studio pictures only (the game brings its own wheels). Call after the export."""
    for index, w in enumerate(wheels):
        bag = Bag()
        side = 1 if w["pos"].x > 0 else -1
        half, r = w["width"] / 2, w["radius"]
        tyre = [(r * 0.62, -half), (r * 0.9, -half), (r, -half * 0.62), (r, half * 0.62), (r * 0.9, half), (r * 0.62, half)]
        place = Matrix.Translation(w["pos"]) @ Matrix.Rotation(math.pi / 2 * side, 4, "Y")
        bag.lathe("TireRubber", tyre, sides=48, loop=True, m=place)
        rim = [(0, half * 0.35), (r * 0.18, half * 0.35), (r * 0.2, half * 0.05), (r * 0.5, half * 0.3), (r * 0.6, half * 0.95), (r * 0.64, half * 0.95)]
        rim += [(r * 0.64, -half * 0.9), (0, -half * 0.9)]
        bag.lathe("ZincAlloy", rim, sides=36, m=place)
        bag.build(f"PreviewWheel{index}")
