# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Studio pictures of the weapon models, for judging them. Not used by the game.

`pictures(slug)` renders what the command line asks for:

    tools/game model weapons/he_cannon --preview                 the usual views
    tools/game model weapons/he_cannon --preview --views side,chase --level 2 --pitch 45 --recoil 0.3
"""

import math
import os

import bpy
from mathutils import Vector

import toylib as tk
import wrig

# Camera direction from the middle of the model (x right, y forward, z up).
VIEWS = {
    "front": (-0.85, 1.15, 0.5), "right": (0.9, 1.1, 0.45), "rear": (0.55, -1.2, 0.55),
    "side": (-1.4, 0.0, 0.12), "side2": (1.4, 0.0, 0.12), "top": (0.0, -0.02, 1.6), "nose": (0.0, 1.4, 0.12),
    "tail": (0.0, -1.4, 0.5), "low": (-0.8, 1.1, 0.02), "under": (-0.5, 0.8, -1.0),
}
USUAL = "front,rear,side,top"


def _world():
    world = bpy.data.worlds.new("Studio")
    world.use_nodes = True
    tree = world.node_tree
    back = next(n for n in tree.nodes if n.type == "BACKGROUND")
    where = tree.nodes.new("ShaderNodeTexCoord")
    split = tree.nodes.new("ShaderNodeSeparateXYZ")
    ramp = tree.nodes.new("ShaderNodeValToRGB")
    stops = ramp.color_ramp.elements
    stops[0].position, stops[0].color = 0.0, (0.10, 0.10, 0.11, 1)
    stops[1].position, stops[1].color = 1.0, (0.75, 0.78, 0.84, 1)
    middle = stops.new(0.35)
    middle.color = (0.32, 0.32, 0.34, 1)
    tree.links.new(where.outputs["Generated"], split.inputs[0])
    tree.links.new(split.outputs["Z"], ramp.inputs["Fac"])
    tree.links.new(ramp.outputs["Color"], back.inputs["Color"])
    back.inputs["Strength"].default_value = 0.8
    return world


def _studio(center, reach, floor_z, size, samples):
    scene = bpy.context.scene
    made = []
    for at, power, width in (((-1.4, 1.2, 1.7), 1.0, 1.2), ((1.8, 0.3, 1.0), 0.4, 0.8), ((0.3, -1.9, 1.5), 0.8, 1.0)):
        light = bpy.data.lights.new("Studio", "AREA")
        light.energy = 15 * power * reach * reach
        light.size = width * reach
        lamp = bpy.data.objects.new("Studio", light)
        scene.collection.objects.link(lamp)
        lamp.location = center + Vector(at) * reach
        lamp.rotation_euler = (center - lamp.location).to_track_quat("-Z", "Y").to_euler()
        made.append(lamp)
    scene.world = _world()

    s = reach * 12
    floor = bpy.data.meshes.new("StudioFloor")
    floor.from_pydata([(-s, -s, floor_z), (s, -s, floor_z), (s, s, floor_z), (-s, s, floor_z)], [], [(0, 1, 2, 3)])
    ground = tk.add_object("StudioFloor", floor)
    m = bpy.data.materials.new("StudioFloor")
    m.use_nodes = True
    shader = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (0.24, 0.23, 0.22, 1)
    shader.inputs["Roughness"].default_value = 0.5
    floor.materials.append(m)
    made.append(ground)

    camera = bpy.data.objects.new("StudioCamera", bpy.data.cameras.new("StudioCamera"))
    scene.collection.objects.link(camera)
    camera.data.clip_end, camera.data.clip_start = reach * 60, reach * 0.004
    scene.camera = camera
    made.append(camera)

    tk.use_one_card(scene)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.view_settings.view_transform = "AgX"
    return camera, ground, made


def _bounds():
    bpy.context.view_layer.update()
    points = [o.matrix_world @ Vector(c) for o in bpy.context.scene.objects
              if o.type == "MESH" and not o.hide_render for c in o.bound_box]
    return (Vector([min(p[i] for p in points) for i in range(3)]),
            Vector([max(p[i] for p in points) for i in range(3)]))


def show_level(level):
    """Shows one level of detail. Parts without that level show their simplest one."""
    families = {}
    for obj in bpy.context.scene.objects:
        if obj.type == "MESH" and "_LOD" in obj.name:
            stem, _, digits = obj.name.split(".")[0].rpartition("_LOD")
            families.setdefault((obj.parent, stem), {})[int(digits)] = obj
    for levels in families.values():
        shown = min(level, max(levels))
        for at, obj in levels.items():
            obj.hide_render = at != shown


def pose(pitch=0.0, yaw=0.0, recoil=0.0):
    """Moves the skeleton the way the game does. Degrees, and units of travel."""
    objects = bpy.data.objects
    for name, axis, value in (("Pitch", 0, pitch), ("Yaw", 2, yaw)):
        if name in objects:
            objects[name].rotation_euler[axis] = math.radians(value)
    if "Recoil" in objects:
        objects["Recoil"].location.y = -recoil


def render(slug, views, level=0, size=(1280, 860), samples=40, tag=""):
    """Renders to captures/models/weapons/<slug><tag>_<view>.png. A view is a name from `VIEWS`,
    "chase" (from behind at 15 units, as the player sees it, enlarged four times), or
    `(name, eye, target, lens)` in weapon space."""
    show_level(level)
    lo, hi = _bounds()
    center, reach = (lo + hi) / 2, (hi - lo).length
    camera, ground, made = _studio(center, reach, lo.z, size, samples)
    folder = os.path.join(tk.ROOT, "captures", "models", "weapons")
    os.makedirs(folder, exist_ok=True)
    scene = bpy.context.scene
    for view in views:
        scene.render.resolution_x, scene.render.resolution_y = size
        name, lens, target = view, 70, center
        if view == "chase":
            # The game's picture is 1080 pixels high for about 55 degrees: 15 units away one unit is
            # 69 pixels. This is a window of 200 pixels out of it.
            down = math.radians(22)
            eye = center + Vector((0.12, -math.cos(down), math.sin(down))) * 15
            scene.render.resolution_x = scene.render.resolution_y = 200
            camera.data.angle = 2 * math.atan(100 / 69 / 15)
        elif isinstance(view, str):
            eye = center + Vector(VIEWS[view]).normalized() * reach * 2.35
            camera.data.lens = lens
        else:
            name, eye, target, lens = view
            eye, target = Vector(eye), Vector(target)
            camera.data.lens = lens
        ground.hide_render = name == "under"
        camera.location = eye
        camera.rotation_euler = (Vector(target) - eye).to_track_quat("-Z", "Y").to_euler()
        path = os.path.join(folder, f"{slug}{tag}_{name}.png")
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        print("preview", path)
    for obj in made:
        bpy.data.objects.remove(obj)


def pictures(slug, close=()):
    """Renders if the script was started with --preview. `close` holds extra close-up views, used by
    their name in `--views`."""
    if not tk.wants_preview():
        return
    named = {view[0]: view for view in close}
    views = [named.get(v, v) for v in (wrig.argument("--views") or USUAL).split(",")]
    level = int(wrig.argument("--level", 0))
    pose(*(float(wrig.argument(f"--{n}", 0)) for n in ("pitch", "yaw", "recoil")))
    tag = f"_lod{level}" if level else ""
    render(slug, views, level, tag=tag + (wrig.argument("--tag") or ""))
