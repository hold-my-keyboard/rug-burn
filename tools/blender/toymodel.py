# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Nodes, poses, checks and studio pictures for the tactical items, pickups and shots.

    base = rm.part("Base", [...objects...])
    lid = rm.part("Lid", [...], parent=base, pivot=(0, -0.5, 0.4))
    rm.pose(lid, "Open", turn=(1, 0, 0, 70))      # the node Lid_Open: where the lid is while the item works
    rm.socket("Muzzle_0", (0, 1, 0.3), base)
    rm.finish("weapons/homing_missiles", views)   # checks, exports, and renders with --preview

Only the finest level is exported: the game makes the simpler ones with a bounded error
(`asset_gen::simplify::complete_model`).
"""

import math
import os
import re
import subprocess
import sys

import bmesh
import bpy
import toylib as tk
from mathutils import Matrix, Vector

tk.PREVIEW.update(
    {
        "Display": ((0.12, 0.85, 0.4), 0.0, 0.3, {"glow": 2.0}),
        "PaperSheet": ((0.92, 0.89, 0.8), 0.0, 0.85, {}),
        "PaperEdge": ((0.93, 0.9, 0.82), 0.0, 0.9, {}),
        "GlowPlastic": ((0.74, 0.97, 0.66), 0.0, 0.5, {"glow": 0.8}),
        "StorageBin": ((0.8, 0.86, 0.89), 0.0, 0.3, {}),
        "SodaLiquid": ((0.04, 0.008, 0.002), 0.0, 0.05, {}),
        "Eraser": ((0.78, 0.25, 0.28), 0.0, 0.85, {}),
        "Graphite": ((0.17, 0.18, 0.19), 0.3, 0.45, {}),
        "PencilPaint": ((0.87, 0.46, 0.01), 0.0, 0.35, {"coat": 0.6}),
        "Canvas": ((0.8, 0.8, 0.8), 0.0, 0.88, {}),
        "PaintedWood": ((0.8, 0.8, 0.8), 0.0, 0.45, {}),
        "LampBulb": ((1.0, 0.67, 0.35), 0.0, 0.4, {"glow": 8.0}),
    }
)


# ---------------------------------------------------------------------------------------------
# Nodes


def part(name, objects, parent=None, pivot=None, angle=38):
    """One node of the model: joins the objects, puts the origin at `pivot`, makes UVs and shading."""
    obj = tk.join(name, objects)
    obj.name = name
    if pivot is not None:
        tk.pivot(obj, pivot)
    if parent is not None:
        adopt(obj, parent)
    tk.uv_cm(obj)
    shade(obj, angle)
    return obj


def shade(obj, angle=38):
    """Smooth normals with crisp edges. A vertex follows the biggest flat area it touches, so plates look flat right
    up to their rounded rims. (Blender's own weighting looks at single triangles and gets that wrong.)"""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.normal_update()
    limit, round_limit, same = math.radians(angle), math.radians(80), math.radians(1.0)
    # Flat areas: neighbours that lie in one plane.
    area = {}
    for start in bm.faces:
        if start.index in area:
            continue
        group, stack = {start.index: start}, [start]
        while stack:
            for edge in stack.pop().edges:
                if len(edge.link_faces) == 2 and edge.calc_face_angle(9.0) < same:
                    for face in edge.link_faces:
                        if face.index not in group:
                            group[face.index] = face
                            stack.append(face)
        total = sum(face.calc_area() for face in group.values())
        area.update(dict.fromkeys(group, total))
    normals = [None] * sum(len(f.loops) for f in bm.faces)
    for vert in bm.verts:
        left = set(vert.link_faces)
        while left:
            fan, stack = [], [left.pop()]
            while stack:
                face = stack.pop()
                fan.append(face)
                for edge in vert.link_edges:
                    if face not in edge.link_faces or len(edge.link_faces) != 2:
                        continue
                    # Tubes and balls come marked as smooth (`toyparts.round_shape`).
                    if edge.calc_face_angle(9.0) <= (round_limit if all(f.smooth for f in edge.link_faces) else limit):
                        for other in edge.link_faces:
                            if other in left:
                                left.remove(other)
                                stack.append(other)
            total = Vector()
            for face in fan:
                loop = next(l for l in face.loops if l.vert is vert)
                total += face.normal * area[face.index] * loop.calc_angle()
            total.normalize()
            for face in fan:
                normals[next(l for l in face.loops if l.vert is vert).index] = tuple(total)
    bm.free()
    for poly in obj.data.polygons:
        poly.use_smooth = True
    obj.data.normals_split_custom_set(normals)
    return obj


def adopt(obj, parent):
    """Makes `parent` the parent of `obj` without moving it. Nodes are never turned at rest, so plain offsets do."""
    bpy.context.view_layer.update()
    at = obj.matrix_world.translation - parent.matrix_world.translation
    obj.parent = parent
    obj.matrix_parent_inverse = Matrix.Identity(4)
    obj.location = at
    return obj


def empty(name, at, parent=None):
    """A node without a mesh, at a position in model space: a pivot for other parts."""
    obj = bpy.data.objects.new(name, None)
    obj.empty_display_size = 0.1
    bpy.context.scene.collection.objects.link(obj)
    obj.location = Vector(at)
    if parent is not None:
        adopt(obj, parent)
    return obj


def socket(name, at, parent=None, forward=(0, 1, 0)):
    """A named point that faces `forward` (that becomes -Z in the game)."""
    obj = empty(name, at, parent)
    obj.rotation_mode = "QUATERNION"
    obj.rotation_quaternion = Vector((0, 1, 0)).rotation_difference(Vector(forward).normalized())
    return obj


def pose(node, suffix, turn=None, move=(0, 0, 0), scale=(1, 1, 1)):
    """An empty `<node>_<suffix>` next to the node: where the node goes. `turn` is (axis x, y, z, degrees) about the
    node's own origin, `move` an offset."""
    obj = bpy.data.objects.new(f"{node.name}_{suffix}", None)
    obj.empty_display_size = 0.1
    bpy.context.scene.collection.objects.link(obj)
    obj.parent = node.parent
    obj.location = node.location + Vector(move)
    obj.scale = scale
    if turn:
        obj.rotation_mode = "QUATERNION"
        obj.rotation_quaternion = Matrix.Rotation(math.radians(turn[3]), 4, Vector(turn[:3])).to_quaternion()
    return obj


# ---------------------------------------------------------------------------------------------
# Checks and export


def kinds():
    """The material kinds the game knows, read from the Rust source so that they cannot drift."""
    with open(os.path.join(tk.ROOT, "crates", "asset_gen", "src", "surface.rs")) as f:
        body = f.read().split("surface_kinds! {", 1)[1].split("\n}\n", 1)[0]
    return set(re.findall(r"^\s*([A-Z][A-Za-z0-9]+)\s+[0-9.]+,", body, re.M))


def check():
    """Stops the script when a material is unknown to the game or a surface is not closed."""
    known = kinds()
    problems = set()
    for obj in bpy.context.scene.objects:
        if obj.type != "MESH":
            continue
        for m in obj.data.materials:
            if m is None or m.name.split(".")[0].split("#")[0] not in known:
                problems.add(f"{obj.name}: slot {m.name if m else 'empty'}")
        used = {}
        for poly in obj.data.polygons:
            for key in poly.edge_keys:
                used[key] = used.get(key, 0) + 1
        open_edges = sum(1 for n in used.values() if n == 1)
        if open_edges:
            problems.add(f"{obj.name}: {open_edges} open edges")
    if problems:
        raise SystemExit("MODEL PROBLEMS " + "; ".join(sorted(problems)))


def stats(label):
    """Prints triangles per node and the size of the model."""
    bpy.context.view_layer.update()
    counts, points = {}, []
    for obj in bpy.context.scene.objects:
        if obj.type == "MESH":
            counts[obj.name] = sum(len(p.vertices) - 2 for p in obj.data.polygons)
            points += [obj.matrix_world @ v.co for v in obj.data.vertices]
    lo = [min(p[i] for p in points) for i in range(3)]
    hi = [max(p[i] for p in points) for i in range(3)]
    print(f"STATS {label}: {sum(counts.values())} triangles, x {lo[0]:.2f}..{hi[0]:.2f}  y {lo[1]:.2f}..{hi[1]:.2f}  z {lo[2]:.2f}..{hi[2]:.2f}")
    print("NODES " + ", ".join(f"{k} {v}" for k, v in counts.items()))


def finish(relative, views=None, **kw):
    """Checks the model, writes `assets/models/<relative>.glb`, and renders it when started with --preview."""
    check()
    stats(relative)
    tk.export(relative)
    if tk.wants_preview():
        studio(relative, views or VIEWS, **kw)


def act(*suffixes):
    """Puts every node with such a pose into it, for pictures of the working item."""
    for obj in list(bpy.context.scene.objects):
        for suffix in suffixes:
            target = bpy.data.objects.get(f"{obj.name}_{suffix}")
            if target:
                obj.location = target.location
                obj.rotation_mode = "QUATERNION"
                obj.rotation_quaternion = target.matrix_basis.to_quaternion()
                obj.scale = target.scale


# ---------------------------------------------------------------------------------------------
# Studio

# (azimuth, elevation, zoom): azimuth 0 looks at the front, 90 at the right side (+X), 180 at the rear.
VIEWS = {"front": (-32, 22, 1.0), "rear": (148, 24, 1.0), "side": (90, 6, 1.0), "chase": (180, 42, 1.0)}


def studio(relative, views, size=(960, 720), samples=40, act_views=None, floor=None):
    """Renders the views into one contact sheet, captures/models/<relative>.png. `act_views` are rendered after all
    nodes went to their `_Open` poses."""
    scene = bpy.context.scene
    bpy.context.view_layer.update()
    points = [obj.matrix_world @ Vector(c) for obj in scene.objects if obj.type == "MESH" for c in obj.bound_box]
    lo = Vector([min(p[i] for p in points) for i in range(3)])
    hi = Vector([max(p[i] for p in points) for i in range(3)])
    center, reach = (lo + hi) / 2, (hi - lo).length
    ground_z = lo.z if floor is None else floor

    plane = bpy.data.meshes.new("Floor")
    s = reach * 14
    plane.from_pydata([(-s, -s, ground_z), (s, -s, ground_z), (s, s, ground_z), (-s, s, ground_z)], [], [(0, 1, 2, 3)])
    ground = tk.add_object("Floor", plane)
    m = bpy.data.materials.new("Floor")
    m.use_nodes = True
    node = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    node.inputs["Base Color"].default_value = (0.34, 0.32, 0.3, 1)
    node.inputs["Roughness"].default_value = 0.45
    plane.materials.append(m)

    for at, power, width in (((-1.5, 1.3, 1.9), 1.0, 1.3), ((1.9, 0.3, 1.2), 0.55, 0.9), ((0.4, -2.0, 1.6), 0.9, 1.1)):
        light = bpy.data.lights.new("Studio", "AREA")
        light.energy = 62 * power * reach * reach
        light.size = width * reach
        lamp = bpy.data.objects.new("Studio", light)
        scene.collection.objects.link(lamp)
        lamp.location = center + Vector(at) * reach
        lamp.rotation_euler = (center - lamp.location).to_track_quat("-Z", "Y").to_euler()
    world = bpy.data.worlds.new("Studio")
    world.use_nodes = True
    sky = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    sky.inputs["Color"].default_value = (0.22, 0.24, 0.28, 1)
    scene.world = world

    camera = bpy.data.objects.new("StudioCamera", bpy.data.cameras.new("StudioCamera"))
    scene.collection.objects.link(camera)
    camera.data.lens = 70
    camera.data.clip_end = reach * 60
    camera.data.clip_start = reach * 0.01
    scene.camera = camera
    tk.use_one_card(scene)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"

    folder = os.path.join(tk.ROOT, "captures", "models", os.path.dirname(relative))
    os.makedirs(folder, exist_ok=True)
    name = os.path.basename(relative)
    paths = []

    def shoot(label, spec):
        az, el, zoom = spec[:3]
        target = Vector(spec[3]) if len(spec) > 3 else center
        a, e = math.radians(az), math.radians(el)
        away = Vector((math.sin(a) * math.cos(e), math.cos(a) * math.cos(e), math.sin(e)))
        camera.location = target + away * reach * 2.1 / zoom
        camera.rotation_euler = (target - camera.location).to_track_quat("-Z", "Y").to_euler()
        ground.hide_render = el < 0
        path = os.path.join(folder, f"{name}__{label}.png")
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        paths.append(path)

    for label, spec in views.items():
        shoot(label, spec)
    if act_views:
        act("Open")
        bpy.context.view_layer.update()
        for label, spec in act_views.items():
            shoot(label, spec)
    sheet = os.path.join(folder, f"{name}.png")
    columns = 2 if len(paths) <= 4 else 3
    subprocess.run(["magick", "montage", *paths, "-tile", f"{columns}x", "-geometry", "+4+4", "-background", "#111", sheet], check=True)
    for path in paths:
        os.remove(path)
    print("SHEET", sheet)


def option(name, default=None):
    """The value of `--name=value` on the command line."""
    for word in sys.argv:
        if word.startswith(f"--{name}="):
            return word.split("=", 1)[1]
    return default
