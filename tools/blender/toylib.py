# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Shared helpers for every model script of the game.

Run a script with `tools/game model vehicles/dustmite` (it calls Blender in the background).

Rules, in short (the long version is docs/ART.md):
  * 1 Blender unit = 1 cm in the game.
  * Vehicles face +Y in Blender and stand on z = 0. In the game that becomes -Z forward, +Y up.
  * Material slots are named after the game's SurfaceKind, optionally with a colour: ColorPlastic#ff8800
  * UVs are in centimetres: one UV unit covers one centimetre of surface.
  * Objects are called Name_LOD0, Name_LOD1, ... Sockets are empties with a plain name.
"""

import json
import math
import os
import sys

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector

# The graphics card for pictures when GAME_GPU does not name one: the spare card. The big one belongs to the person at
# the computer.
SPARE_CARD = "3090 Ti"

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
MODELS = os.path.join(ROOT, "assets", "models")

# Preview look per slot: colour, metallic, roughness, extra. Only for the preview renders; the game
# has its own materials. Slots that are missing here still work and show up grey.
PREVIEW = {
    "BodyPaint": ((0.62, 0.02, 0.012), 0.3, 0.25, {"coat": 1.0}),
    "TrimPaint": ((0.9, 0.86, 0.74), 0.1, 0.3, {"coat": 1.0}),
    "ColorPlastic": ((0.8, 0.8, 0.8), 0.0, 0.35, {}),
    "BlackPlastic": ((0.012, 0.012, 0.014), 0.0, 0.5, {}),
    "WindowTint": ((0.004, 0.005, 0.007), 0.0, 0.05, {}),
    "Chrome": ((0.75, 0.77, 0.8), 1.0, 0.08, {}),
    "ZincAlloy": ((0.4, 0.41, 0.42), 1.0, 0.42, {}),
    "Gunmetal": ((0.05, 0.055, 0.065), 1.0, 0.36, {}),
    "BrushedSteel": ((0.45, 0.46, 0.48), 1.0, 0.3, {}),
    "EnamelMetal": ((0.8, 0.8, 0.8), 0.0, 0.3, {"coat": 0.7}),
    "Copper": ((0.6, 0.2, 0.06), 1.0, 0.28, {}),
    "Brass": ((0.6, 0.37, 0.09), 1.0, 0.28, {}),
    "TireRubber": ((0.012, 0.012, 0.012), 0.0, 0.85, {}),
    "HeadlightLens": ((1.0, 0.9, 0.7), 0.0, 0.1, {"glow": 6.0}),
    "TaillightLens": ((1.0, 0.02, 0.01), 0.0, 0.15, {"glow": 3.0}),
    "SignalLens": ((1.0, 0.3, 0.01), 0.0, 0.15, {"glow": 3.0}),
    "HotMetal": ((1.0, 0.15, 0.02), 0.6, 0.5, {"glow": 1.0}),
    "EnergyGlow": ((0.1, 0.6, 1.0), 0.0, 0.3, {"glow": 6.0}),
    "ColorGlow": ((0.9, 0.9, 0.9), 0.0, 0.3, {"glow": 4.0}),
    "InteriorDark": ((0.02, 0.02, 0.025), 0.0, 0.7, {}),
    "OakVarnish": ((0.45, 0.21, 0.07), 0.0, 0.4, {}),
    "PineRaw": ((0.7, 0.5, 0.27), 0.0, 0.7, {}),
    "WalnutDark": ((0.11, 0.045, 0.02), 0.0, 0.4, {}),
    "Cardboard": ((0.46, 0.27, 0.11), 0.0, 0.85, {}),
    "Quilt": ((0.05, 0.12, 0.3), 0.0, 0.9, {}),
    "Denim": ((0.045, 0.09, 0.18), 0.0, 0.9, {}),
    "Leather": ((0.15, 0.06, 0.03), 0.0, 0.55, {}),
    "Plush": ((0.48, 0.26, 0.1), 0.0, 1.0, {}),
    "TrackPlastic": ((1.0, 0.14, 0.01), 0.0, 0.25, {}),
    "SodaLiquid": ((0.042, 0.008, 0.002), 0.0, 0.04, {}),
    "Eraser": ((0.78, 0.25, 0.28), 0.0, 0.85, {}),
}


def contract(slug):
    """The row of the vehicle table for a shell, with positions already in Blender axes."""
    with open(os.path.join(HERE, "contract.json")) as f:
        row = next(r for r in json.load(f) if r["slug"] == slug)

    def convert(value):
        if isinstance(value, list) and len(value) == 3 and all(isinstance(n, (int, float)) for n in value):
            return game(value)
        if isinstance(value, list):
            return [convert(v) for v in value]
        if isinstance(value, dict):
            return {k: (v if k in ("half", "size") else convert(v)) for k, v in value.items()}
        return value

    keep = ("size", "budget", "turret_limits")
    return {k: (v if k in keep else convert(v)) for k, v in row.items()}


def game(v):
    """Game position (x right, y up, -z forward) to Blender (x right, +y forward, z up)."""
    return Vector((v[0], -v[2], v[1]))


def start():
    """An empty scene in centimetres."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    unit = bpy.context.scene.unit_settings
    unit.system = "NONE"
    return bpy.context.scene


# ---------------------------------------------------------------------------------------------
# Materials


def material(slot, color=None):
    """The material for a slot. `color` is "#rrggbb" for slots that are tinted per part."""
    name = slot + (color.lower() if color else "")
    found = bpy.data.materials.get(name)
    if found:
        return found
    m = bpy.data.materials.new(name)
    base, metallic, roughness, extra = PREVIEW.get(slot, ((0.5, 0.5, 0.5), 0.0, 0.6, {}))
    if color:
        srgb = [int(color[i : i + 2], 16) / 255 for i in (1, 3, 5)]
        tint = tuple(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in srgb)
        # The game multiplies the tint with the slot's own colour. Greys from 0.8 up stand for white.
        own = base if slot in PREVIEW and min(base) < 0.75 else (1.0, 1.0, 1.0)
        base = tuple(t * o for t, o in zip(tint, own))
    m.use_nodes = True
    node = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    node.inputs["Base Color"].default_value = (*base, 1.0)
    node.inputs["Metallic"].default_value = metallic
    node.inputs["Roughness"].default_value = roughness
    if "coat" in extra:
        node.inputs["Coat Weight"].default_value = extra["coat"]
        node.inputs["Coat Roughness"].default_value = 0.04
    if "glow" in extra:
        node.inputs["Emission Color"].default_value = (*base, 1.0)
        node.inputs["Emission Strength"].default_value = extra["glow"]
    m.diffuse_color = (*base, 1.0)
    return m


def paint(obj, slot, color=None):
    """Gives the whole object one material."""
    obj.data.materials.clear()
    obj.data.materials.append(material(slot, color))
    return obj


# ---------------------------------------------------------------------------------------------
# Building


def add_object(name, mesh, parent=None):
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    if parent:
        obj.parent = parent
    return obj


def from_bmesh(name, bm, slot=None, color=None, parent=None):
    mesh = bpy.data.meshes.new(name)
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    obj = add_object(name, mesh, parent)
    if slot:
        paint(obj, slot, color)
    return obj


def box(name, size, at=(0, 0, 0), slot=None, color=None, bevel=0.0, segments=3):
    """A box with rounded edges, centred on `at`."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts)
    bmesh.ops.translate(bm, vec=Vector(at), verts=bm.verts)
    obj = from_bmesh(name, bm, slot, color)
    if bevel:
        soften(obj, bevel, segments)
    return obj


def cylinder(name, radius, depth, at=(0, 0, 0), axis="Z", slot=None, color=None, sides=48, bevel=0.0, radius2=None):
    """A cylinder or cone along X, Y or Z, centred on `at`."""
    bm = bmesh.new()
    bmesh.ops.create_cone(
        bm, cap_ends=True, segments=sides, radius1=radius,
        radius2=radius if radius2 is None else radius2, depth=depth,
    )
    turn = {"X": Euler((0, math.pi / 2, 0)), "Y": Euler((-math.pi / 2, 0, 0)), "Z": Euler((0, 0, 0))}[axis]
    bmesh.ops.transform(bm, matrix=Matrix.Translation(Vector(at)) @ turn.to_matrix().to_4x4(), verts=bm.verts)
    obj = from_bmesh(name, bm, slot, color)
    if bevel:
        soften(obj, bevel, 2)
    return obj


def loft(name, sections, closed_ends=True, slot=None, color=None):
    """Skins a list of cross-sections. Every section is the same number of points, in order."""
    bm = bmesh.new()
    rings = [[bm.verts.new(Vector(p)) for p in ring] for ring in sections]
    for a, b in zip(rings, rings[1:]):
        n = len(a)
        for i in range(n):
            bm.faces.new((a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]))
    if closed_ends:
        bm.faces.new(list(reversed(rings[0])))
        bm.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return from_bmesh(name, bm, slot, color)


def tube(name, points, radius, slot=None, color=None, sides=12, closed=False):
    """A round bar through points: roll cages, exhausts, cables."""
    curve = bpy.data.curves.new(name, "CURVE")
    curve.dimensions = "3D"
    curve.bevel_depth = radius
    curve.bevel_resolution = max(1, sides // 4 - 1)
    curve.use_fill_caps = True
    spline = curve.splines.new("POLY")
    spline.points.add(len(points) - 1)
    for p, co in zip(spline.points, points):
        p.co = (*co, 1.0)
    spline.use_cyclic_u = closed
    obj = bpy.data.objects.new(name, curve)
    bpy.context.scene.collection.objects.link(obj)
    obj = to_mesh(obj)
    if slot:
        paint(obj, slot, color)
    return obj


def text(name, body, size, depth, slot=None, color=None, bevel=0.0):
    """Solid letters lying in the XY plane, centred, extruded along Z."""
    curve = bpy.data.curves.new(name, "FONT")
    curve.body = body
    curve.size = size
    curve.extrude = depth / 2
    curve.bevel_depth = bevel
    curve.align_x, curve.align_y = "CENTER", "CENTER"
    obj = bpy.data.objects.new(name, curve)
    bpy.context.scene.collection.objects.link(obj)
    obj = to_mesh(obj)
    if slot:
        paint(obj, slot, color)
    return obj


def to_mesh(obj):
    """Applies modifiers and turns curves and text into a plain mesh object of the same name."""
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(obj.evaluated_get(graph), depsgraph=graph)
    name, parent, matrix = obj.name, obj.parent, obj.matrix_world.copy()
    bpy.data.objects.remove(obj)
    new = add_object(name, mesh)
    new.matrix_world = matrix
    if parent:
        new.parent = parent
        new.matrix_parent_inverse = parent.matrix_world.inverted()
    return new


def modify(obj, kind, **settings):
    """Adds a modifier and applies it at once. Returns the (new) object."""
    mod = obj.modifiers.new(kind.title(), kind)
    for key, value in settings.items():
        setattr(mod, key, value)
    bpy.context.view_layer.update()
    return to_mesh(obj)


def soften(obj, width, segments=3, angle=30):
    """Rounds every edge sharper than `angle` degrees, in place."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    limit = math.radians(angle)
    edges = [e for e in bm.edges if len(e.link_faces) == 2 and e.calc_face_angle(0) > limit]
    bmesh.ops.bevel(bm, geom=edges, offset=width, segments=segments, profile=0.5, affect="EDGES", clamp_overlap=True)
    bm.to_mesh(obj.data)
    bm.free()
    return obj


def cut(obj, cutter, keep_cutter=False):
    """Subtracts another object."""
    bpy.context.view_layer.update()
    obj = modify(obj, "BOOLEAN", object=cutter, operation="DIFFERENCE", solver="EXACT")
    if not keep_cutter:
        bpy.data.objects.remove(cutter)
    return obj


def mirror_x(obj):
    """Adds the mirror image across the middle plane (x = 0)."""
    return modify(obj, "MIRROR", use_axis=(True, False, False), use_clip=True, merge_threshold=0.001)


def join(name, objects):
    """Merges objects into one, keeping their materials. Transforms are applied."""
    # Positions set from Python only reach matrix_world after an update.
    bpy.context.view_layer.update()
    bm = bmesh.new()
    slots = []
    for obj in objects:
        mesh = obj.data.copy()
        mesh.transform(obj.matrix_world)
        if obj.matrix_world.determinant() < 0:
            mesh.flip_normals()
        remap = []
        for m in obj.data.materials:
            if m not in slots:
                slots.append(m)
            remap.append(slots.index(m))
        for poly in mesh.polygons:
            poly.material_index = remap[poly.material_index] if remap else 0
        bm.from_mesh(mesh)
        bpy.data.meshes.remove(mesh)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for m in slots:
        mesh.materials.append(m)
    for obj in objects:
        bpy.data.objects.remove(obj)
    return add_object(name, mesh)


def socket(name, at, parent=None, rotation=(0, 0, 0)):
    """A named point: muzzle, mount, exhaust. Not visible."""
    obj = bpy.data.objects.new(name, None)
    obj.empty_display_size = 0.3
    bpy.context.scene.collection.objects.link(obj)
    obj.location = Vector(at)
    obj.rotation_euler = Euler(rotation)
    if parent:
        obj.parent = parent
    return obj


def pivot(obj, at):
    """Moves the origin of an object without moving its mesh. Rotating parts need this."""
    bpy.context.view_layer.update()
    at = Vector(at)
    offset = obj.matrix_world.inverted() @ at
    obj.data.transform(Matrix.Translation(-offset))
    obj.matrix_world = obj.matrix_world @ Matrix.Translation(offset)
    return obj


# ---------------------------------------------------------------------------------------------
# Finishing


def shade(obj, angle=35):
    """Smooth shading with crisp edges, and normals that follow the big faces."""
    mesh = obj.data
    for poly in mesh.polygons:
        poly.use_smooth = True
    mesh.set_sharp_from_angle(angle=math.radians(angle))
    mod = obj.modifiers.new("Weighted", "WEIGHTED_NORMAL")
    mod.keep_sharp = True
    return obj


def uv_cm(obj):
    """Box-projected UVs, one unit per centimetre."""
    mesh = obj.data
    layer = mesh.uv_layers.active or mesh.uv_layers.new(name="UVMap")
    for poly in mesh.polygons:
        n = poly.normal
        axis = max(range(3), key=lambda i: abs(n[i]))
        for loop in poly.loop_indices:
            x, y, z = mesh.vertices[mesh.loops[loop].vertex_index].co
            layer.data[loop].uv = {0: (y, z), 1: (x, z), 2: (x, y)}[axis]
    return obj


def finish(obj, levels=(1.0, 0.42, 0.16, 0.05), angle=35, uv=True):
    """Shading, UVs and simpler copies. The object becomes `<name>_LOD0`, the copies `_LOD1`, ..."""
    name = obj.name
    if uv:
        uv_cm(obj)
    shade(obj, angle)
    obj.name = f"{name}_LOD0"
    out = [obj]
    for level, ratio in enumerate(levels[1:], start=1):
        copy = obj.copy()
        copy.data = obj.data.copy()
        copy.name = f"{name}_LOD{level}"
        bpy.context.scene.collection.objects.link(copy)
        mod = copy.modifiers.new("Decimate", "DECIMATE")
        mod.ratio = ratio
        # Shape first, then shading.
        copy.modifiers.move(len(copy.modifiers) - 1, 0)
        out.append(copy)
    return out


def export(relative):
    """Writes assets/models/<relative>.glb."""
    path = os.path.join(MODELS, relative + ".glb")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=path, export_format="GLB", export_yup=True, export_apply=True, export_normals=True,
        export_tangents=False, export_materials="EXPORT", export_image_format="NONE",
        export_animations=False, export_skins=False, export_morph=False, export_extras=False,
        export_cameras=False, export_lights=False,
    )
    print(f"exported {path} ({os.path.getsize(path) / 1024:.0f} KiB)")
    return path


def preview(relative, views=("front", "rear", "side", "top"), size=(1280, 860), samples=48, level=0):
    """Studio renders of the scene to captures/models/<relative>_<view>.png."""
    scene = bpy.context.scene
    for obj in list(scene.objects):
        if obj.type == "MESH" and "_LOD" in obj.name:
            obj.hide_render = not obj.name.split(".")[0].endswith(f"_LOD{level}")
    bpy.context.view_layer.update()
    points = [
        obj.matrix_world @ Vector(c)
        for obj in scene.objects if obj.type == "MESH" and not obj.hide_render
        for c in obj.bound_box
    ]
    lo = Vector([min(p[i] for p in points) for i in range(3)])
    hi = Vector([max(p[i] for p in points) for i in range(3)])
    center, reach = (lo + hi) / 2, (hi - lo).length

    made = []
    floor = bpy.data.meshes.new("PreviewFloor")
    s = reach * 12
    floor.from_pydata([(-s, -s, lo.z), (s, -s, lo.z), (s, s, lo.z), (-s, s, lo.z)], [], [(0, 1, 2, 3)])
    ground = add_object("PreviewFloor", floor)
    m = bpy.data.materials.new("PreviewFloor")
    m.use_nodes = True
    node = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    node.inputs["Base Color"].default_value = (0.18, 0.17, 0.16, 1)
    node.inputs["Roughness"].default_value = 0.35
    floor.materials.append(m)
    made.append(ground)

    for at, power, width in (((-1.4, 1.2, 1.7), 1.0, 1.2), ((1.8, 0.4, 1.1), 0.45, 0.8), ((0.3, -1.9, 1.4), 0.7, 1.0)):
        light = bpy.data.lights.new("Preview", "AREA")
        light.energy = 26 * power * reach * reach
        light.size = width * reach
        lamp = bpy.data.objects.new("Preview", light)
        scene.collection.objects.link(lamp)
        lamp.location = center + Vector(at) * reach
        lamp.rotation_euler = (center - lamp.location).to_track_quat("-Z", "Y").to_euler()
        made.append(lamp)
    world = bpy.data.worlds.new("Preview")
    world.use_nodes = True
    background = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    background.inputs["Color"].default_value = (0.05, 0.055, 0.065, 1)
    scene.world = world

    camera = bpy.data.objects.new("PreviewCamera", bpy.data.cameras.new("PreviewCamera"))
    scene.collection.objects.link(camera)
    camera.data.lens = 70
    camera.data.clip_end = reach * 40
    camera.data.clip_start = reach * 0.01
    scene.camera = camera
    made.append(camera)

    use_one_card(scene)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.view_settings.view_transform = "AgX"

    angles = {
        "front": (-0.75, 1.15, 0.55), "rear": (0.8, -1.15, 0.6), "side": (-1.4, 0.0, 0.18),
        "top": (0.0, 0.02, 1.6), "nose": (0.0, 1.4, 0.2), "tail": (0.0, -1.4, 0.25),
        "low": (-0.8, 1.1, 0.08), "under": (-0.5, 0.8, -1.0),
    }
    folder = os.path.join(ROOT, "captures", "models", os.path.dirname(relative))
    os.makedirs(folder, exist_ok=True)
    paths = []
    for view in views:
        ground.hide_render = view == "under"
        camera.location = center + Vector(angles[view]).normalized() * reach * 2.35
        camera.rotation_euler = (center - camera.location).to_track_quat("-Z", "Y").to_euler()
        path = os.path.join(folder, f"{os.path.basename(relative)}_{view}.png")
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        paths.append(path)
        print("preview", path)
    for obj in made:
        bpy.data.objects.remove(obj)
    return paths


def use_one_card(scene):
    """Cycles on the one graphics card named in GAME_GPU (tools/game reads it from .dev-env). Without that card there is no
    picture: Cycles would fall back to the processor and take it from everybody else for minutes."""
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "OPTIX"
    prefs.get_devices()
    wanted = os.environ.get("GAME_GPU") or SPARE_CARD
    for device in prefs.devices:
        device.use = device.type == "OPTIX" and wanted.lower() in device.name.lower()
    used = [device.name for device in prefs.devices if device.use]
    if not used:
        raise SystemExit(f"no picture (a model that was exported before this is complete): no graphics card with '{wanted}' in its name, set GAME_GPU")
    print("pictures on", ", ".join(used))
    scene.cycles.device = "GPU"


def wants_preview():
    """Whether the script was started with --preview."""
    return "--preview" in sys.argv
