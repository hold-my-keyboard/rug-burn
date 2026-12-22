# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Pictures and numbers to judge a model by, and the start of every script."""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector

from softshape import tk

# Preview colours for the slots toylib does not know yet. Only the Blender renders use them.
tk.PREVIEW.update(
    {
        "BedSheet": ((0.62, 0.68, 0.78), 0.0, 0.88, {}),
        "Knit": ((0.7, 0.7, 0.7), 0.0, 0.95, {}),
        "Canvas": ((0.7, 0.7, 0.7), 0.0, 0.88, {}),
        "SneakerRubber": ((0.85, 0.83, 0.78), 0.0, 0.55, {}),
        "ColorLeather": ((0.7, 0.7, 0.7), 0.0, 0.55, {}),
        "DustFluff": ((0.3, 0.29, 0.28), 0.0, 1.0, {}),
        "PaperSheet": ((0.85, 0.83, 0.78), 0.0, 0.85, {}),
        "LampShade": ((0.9, 0.78, 0.55), 0.0, 0.9, {"glow": 0.4}),
        "StorageBin": ((0.7, 0.78, 0.82), 0.0, 0.36, {}),
        "PaintedWood": ((0.8, 0.8, 0.8), 0.0, 0.45, {}),
        "Cardboard": ((0.46, 0.27, 0.11), 0.0, 0.85, {}),
    }
)


def start():
    return tk.start()


def options():
    """`key=value` arguments after `--`, for experiments: numbers become floats."""
    out = {}
    for a in sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []:
        if "=" in a:
            key, value = a.split("=", 1)
            try:
                out[key] = float(value)
            except ValueError:
                out[key] = value
    return out


def report(objects, label=""):
    """Prints triangles, size and whether the surface is closed, so mistakes show up at once."""
    total = 0
    for obj in objects:
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        tris = sum(len(p.verts) - 2 for p in bm.faces)
        open_edges = sum(1 for e in bm.edges if len(e.link_faces) != 2)
        volume = bm.calc_volume(signed=True)
        lo = [min(v.co[i] for v in bm.verts) for i in range(3)] if bm.verts else [0, 0, 0]
        hi = [max(v.co[i] for v in bm.verts) for i in range(3)] if bm.verts else [0, 0, 0]
        bm.free()
        total += tris
        print(
            f"  {obj.name:<24} tris {tris:>6}  open edges {open_edges:>4}  volume {volume:>10.1f}  "
            f"x {lo[0]:.1f}..{hi[0]:.1f}  y {lo[1]:.1f}..{hi[1]:.1f}  z {lo[2]:.1f}..{hi[2]:.1f}"
        )
    print(f"  {label} total triangles {total}")
    return total


def studio(ground=(0.2, 0.11, 0.055), sun=(-0.42, 0.62, -0.5), strength=4.2, sky=0.22):
    """Light like in the bedroom: low warm sun from the window, soft bluish fill, wooden floor."""
    scene = bpy.context.scene
    if scene.camera and scene.camera.name.startswith("Shoot"):
        return scene.camera
    floor = bpy.data.meshes.new("ShootFloor")
    s = 1500.0
    floor.from_pydata([(-s, -s, 0), (s, -s, 0), (s, s, 0), (-s, s, 0)], [], [(0, 1, 2, 3)])
    m = bpy.data.materials.new("ShootFloor")
    m.use_nodes = True
    node = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    node.inputs["Base Color"].default_value = (*ground, 1)
    node.inputs["Roughness"].default_value = 0.35
    floor.materials.append(m)
    tk.add_object("ShootFloor", floor)
    light = bpy.data.lights.new("ShootSun", "SUN")
    light.energy, light.angle, light.color = strength, 0.03, (1.0, 0.86, 0.68)
    lamp = tk.add_object("ShootSun", light)
    lamp.rotation_euler = Vector(sun).to_track_quat("-Z", "Y").to_euler()
    world = bpy.data.worlds.new("Shoot")
    world.use_nodes = True
    back = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    back.inputs["Color"].default_value = (0.62, 0.74, 0.95, 1)
    back.inputs["Strength"].default_value = sky
    scene.world = world
    camera = tk.add_object("ShootCamera", bpy.data.cameras.new("ShootCamera"))
    camera.data.clip_start, camera.data.clip_end = 0.05, 5000.0
    scene.camera = camera
    tk.use_one_card(scene)
    scene.cycles.use_denoising = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = 0.25
    return camera


def shoot(name, eye, target, fov=40.0, size=(960, 610), samples=16):
    """One picture to captures/models/soft/<name>.png, with the camera where a car would be."""
    camera = studio()
    scene = bpy.context.scene
    camera.location = Vector(eye)
    camera.rotation_euler = (Vector(target) - Vector(eye)).to_track_quat("-Z", "Y").to_euler()
    camera.data.sensor_fit = "VERTICAL"
    camera.data.angle = math.radians(fov)
    scene.cycles.samples = samples
    scene.render.resolution_x, scene.render.resolution_y = size
    path = os.path.join(tk.ROOT, "captures", "models", "soft", name + ".png")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    print("preview", path)
    return path


def preview_print(slot_color="Quilt", patch=15.0):
    """Gives the quilt a patchwork in the preview pictures only, to judge scale and stretching. The game
    has its own textures."""
    m = bpy.data.materials.get(slot_color)
    if not m or m.node_tree.nodes.get("PreviewChecker"):
        return
    tree = m.node_tree
    node = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    uv = tree.nodes.new("ShaderNodeUVMap")
    checker = tree.nodes.new("ShaderNodeTexChecker")
    checker.name = "PreviewChecker"
    checker.inputs["Scale"].default_value = 1.0 / patch
    checker.inputs["Color1"].default_value = (0.035, 0.085, 0.23, 1)
    checker.inputs["Color2"].default_value = (0.09, 0.2, 0.42, 1)
    tree.links.new(uv.outputs["UV"], checker.inputs["Vector"])
    tree.links.new(checker.outputs["Color"], node.inputs["Base Color"])
