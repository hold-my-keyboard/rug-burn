# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Contact sheets for judging the muscle shells: several views in one picture, with stand-in wheels.

    tools/game model vehicles/brickhouse --sheet front34,rear34,side,front --chrome

`--chrome` dresses the paint in a mirror under striped lights: every dent in a panel bends the stripes.
`--clear` makes the windows see-through, as they are in the game with ray tracing.
`--without Part_Hood,Part_Side` leaves nodes out whose names start like that, to see what is below.
Pictures go to captures/models/vehicles/<slug>_<sheet name>.png. Nothing here ends up in the model.
"""

import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector

import toylib as tk

# Light of lit lenses in the previews: weak enough to see the glass and what is behind it.
LAMP_LIGHT = 0.9

VIEWS = {
    # Camera position relative to the car (x right, y forward, z up), target, focal length.
    "front34": ((-6.6, 10.4, 4.2), (0, 0.2, 0.85), 62),
    "low34": ((-5.2, 9.8, 0.9), (0, 0.4, 0.95), 62),
    "rear34": ((6.8, -10.4, 4.8), (0, -0.2, 0.85), 62),
    "side": ((-22, 0.0, 1.9), (0, 0.0, 0.95), 95),
    "right": ((22, 0.0, 1.9), (0, 0.0, 0.95), 95),
    "front": ((0, 16, 1.7), (0, 0, 0.95), 100),
    "rear": ((0, -16, 1.9), (0, 0, 0.95), 100),
    "top": ((-0.01, 0.0, 19), (0, 0, 0), 85),
    "high": ((-5.5, 6.5, 9.0), (0, 0, 0.8), 62),
    "nose": ((-2.6, 6.4, 1.7), (-0.35, 3.2, 0.85), 70),
    "tail": ((2.8, -6.6, 2.0), (0.35, -3.2, 0.9), 70),
    "tip": ((1.9, -6.6, 1.35), (0.72, -3.5, 0.46), 110),
    "hood": ((-1.6, 5.6, 4.4), (0, 2.0, 1.2), 60),
    "cabin": ((-5.2, 1.6, 2.7), (-0.3, -0.4, 1.4), 60),
    "deck": ((2.4, -6.0, 4.0), (0, -2.2, 1.35), 60),
    "flank": ((-6.5, -1.6, 1.6), (-1.2, -0.6, 0.95), 55),
    "arch": ((-4.6, 4.2, 0.9), (-1.2, 2.2, 0.75), 60),
    "under": ((-3.0, 0.4, -13.0), (0, 0, 0.5), 66),
    "driver": ((-4.2, -0.2, 2.3), (-0.2, 0.25, 1.1), 62),
    "chase": ((0.0, -13.5, 5.2), (0, 0.8, 1.1), 50),
}


def option(name, default=None):
    """`--name value` from the command line."""
    if name in sys.argv:
        i = sys.argv.index(name)
        if i + 1 < len(sys.argv) and not sys.argv[i + 1].startswith("--"):
            return sys.argv[i + 1]
        return default if default is not None else True
    return None


def _emitter(name, at, size, look_at, color, strength):
    mesh = bpy.data.meshes.new(name)
    w, h = size[0] / 2, size[1] / 2
    mesh.from_pydata([(-w, -h, 0), (w, -h, 0), (w, h, 0), (-w, h, 0)], [], [(0, 1, 2, 3)])
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    tree = m.node_tree
    tree.nodes.clear()
    emission = tree.nodes.new("ShaderNodeEmission")
    emission.inputs["Color"].default_value = (*color, 1)
    emission.inputs["Strength"].default_value = strength
    out = tree.nodes.new("ShaderNodeOutputMaterial")
    tree.links.new(emission.outputs[0], out.inputs[0])
    mesh.materials.append(m)
    obj = tk.add_object(name, mesh)
    obj.location = Vector(at)
    obj.rotation_euler = (Vector(look_at) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    obj.visible_camera = False
    return obj


def _wheel(at, radius, width, side):
    """Tyre, dish and spokes, just enough to judge how the car stands."""
    x, y, z = at
    made = []
    tyre = tk.cylinder("PreviewTyre", radius, width, at, "X", "TireRubber", sides=64, bevel=width * 0.16)
    made.append(tyre)
    face = x + side * (width / 2 + 0.004)
    made.append(tk.cylinder("PreviewRim", radius * 0.66, 0.03, (face, y, z), "X", "Chrome", sides=64, bevel=0.01))
    made.append(tk.cylinder("PreviewDish", radius * 0.56, 0.04, (face, y, z), "X", "BlackPlastic", sides=64))
    for k in range(5):
        a = math.tau * k / 5
        bar = tk.box("PreviewSpoke", (0.05, radius * 0.17, radius * 0.6), (0, 0, radius * 0.3), "BrushedSteel", bevel=0.015)
        bar.location = (face + side * 0.005, y, z)
        bar.rotation_euler = (a, 0, 0)
        made.append(bar)
    return made


def show_level(model, level):
    """Leaves only one level of detail visible, without the nodes named by `--without`."""
    away = (option("--without") or "").split(",")
    for obj in model:
        node, _, lod = obj.name.split(".")[0].rpartition("_LOD")
        obj.hide_render = lod != level or any(a and node.startswith(a) for a in away)


def sheet(slug, contract, views, name="sheet", tile=(960, 620), samples=40, columns=2, chrome=False):
    """Renders `views` into one picture and returns its path."""
    scene = bpy.context.scene
    made = []
    model = [o for o in scene.objects if o.type == "MESH" and "_LOD" in o.name]
    if "--nowheels" not in sys.argv:
        for wheel in contract["wheels"]:
            p = wheel["pos"]
            made += _wheel(p, wheel["radius"], wheel["width"], 1 if p.x > 0 else -1)

    floor = bpy.data.meshes.new("PreviewFloor")
    s = 60
    floor.from_pydata([(-s, -s, 0), (s, -s, 0), (s, s, 0), (-s, s, 0)], [], [(0, 1, 2, 3)])
    m = bpy.data.materials.new("PreviewFloor")
    m.use_nodes = True
    node = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    node.inputs["Base Color"].default_value = (0.13, 0.12, 0.115, 1)
    node.inputs["Roughness"].default_value = 0.4
    floor.materials.append(m)
    ground = tk.add_object("PreviewFloor", floor)
    made.append(ground)

    for m in bpy.data.materials:
        node = next((n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None) if m.use_nodes else None
        if node and m.name.endswith("Lens"):
            node.inputs["Emission Strength"].default_value = LAMP_LIGHT
        if node and m.name == "WindowTint" and "--clear" in sys.argv:
            node.inputs["Alpha"].default_value = 0.3
    if chrome:
        paint = next((m for m in bpy.data.materials if m.name == "BodyPaint"), None)
        if paint:
            node = next(n for n in paint.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
            node.inputs["Base Color"].default_value = (0.8, 0.8, 0.8, 1)
            node.inputs["Metallic"].default_value = 1.0
            node.inputs["Roughness"].default_value = 0.03
            node.inputs["Coat Weight"].default_value = 0.0
        for k in range(9):
            made.append(_emitter("PreviewTube", (0, -16 + 4 * k, 12), (40, 1.2), (0, -16 + 4 * k, 0), (1, 1, 1), 3))
            made.append(_emitter("PreviewTube", (-16, 0, 0.6 + 1.5 * k), (40, 0.5), (0, 0, 0.6 + 1.5 * k), (1, 1, 1), 2))
            made.append(_emitter("PreviewTube", (16, 0, 0.6 + 1.5 * k), (40, 0.5), (0, 0, 0.6 + 1.5 * k), (1, 1, 1), 2))
    else:
        made.append(_emitter("PreviewKey", (-5, 4, 13), (11, 15), (0, 0, 0), (1, 0.97, 0.92), 5.0))
        made.append(_emitter("PreviewSide", (15, 3, 5), (16, 5), (0, 0, 1), (0.85, 0.92, 1), 2.2))
        made.append(_emitter("PreviewStrip", (-15, 1, 4.5), (18, 2.6), (0, 0, 1), (1, 1, 1), 3.0))
        made.append(_emitter("PreviewBack", (2, -16, 7), (14, 5), (0, 0, 1), (1, 0.95, 0.9), 3.0))
        made.append(_emitter("PreviewFront", (0, 18, 5), (16, 3), (0, 0, 1), (1, 1, 1), 1.6))
    below = _emitter("PreviewBelow", (-7, 6, -12), (14, 14), (0, 0, 0), (1, 1, 1), 5.0)
    made.append(below)
    world = bpy.data.worlds.new("Preview")
    world.use_nodes = True
    background = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    background.inputs["Color"].default_value = (0.035, 0.04, 0.05, 1)
    background.inputs["Strength"].default_value = 1.0
    scene.world = world

    camera = bpy.data.objects.new("PreviewCamera", bpy.data.cameras.new("PreviewCamera"))
    scene.collection.objects.link(camera)
    camera.data.clip_start, camera.data.clip_end = 0.05, 400
    scene.camera = camera
    made.append(camera)
    tk.use_one_card(scene)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 6
    scene.render.use_persistent_data = True
    scene.render.resolution_x, scene.render.resolution_y = tile
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"

    folder = os.path.join(tk.ROOT, "captures", "models", "vehicles")
    os.makedirs(folder, exist_ok=True)
    tiles = []
    for view in views:
        view, _, level = view.partition("@")
        show_level(model, level or "0")
        at, target, lens = VIEWS[view]
        ground.hide_render = view == "under"
        below.hide_render = view != "under"
        camera.location = Vector(at)
        up = "Y"
        camera.rotation_euler = (Vector(target) - camera.location).to_track_quat("-Z", up).to_euler()
        if view == "top":
            camera.rotation_euler = (0, 0, math.pi / 2)
        camera.data.lens = lens
        path = os.path.join(folder, f"{slug}_tile_{view}.png")
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        image = bpy.data.images.load(path, check_existing=False)
        pixels = np.empty(len(image.pixels), np.float32)
        image.pixels.foreach_get(pixels)
        tiles.append(pixels.reshape(tile[1], tile[0], 4))
        bpy.data.images.remove(image)
        os.remove(path)
    rows = math.ceil(len(tiles) / columns)
    canvas = np.zeros((rows * tile[1], min(columns, len(tiles)) * tile[0], 4), np.float32)
    canvas[..., 3] = 1
    for i, t in enumerate(tiles):
        r, c = divmod(i, columns)
        top = canvas.shape[0] - (r + 1) * tile[1]
        canvas[top : top + tile[1], c * tile[0] : (c + 1) * tile[0]] = t
    image = bpy.data.images.new("Sheet", canvas.shape[1], canvas.shape[0])
    image.pixels.foreach_set(canvas.ravel())
    path = os.path.join(folder, f"{slug}_{name}.png")
    image.filepath_raw = path
    image.file_format = "PNG"
    image.save()
    print("sheet", path)
    for obj in made:
        bpy.data.objects.remove(obj)
    return path


def from_command_line(slug, contract):
    """Runs `--sheet view,view@2,... [--name x] [--chrome] [--tile 960x620] [--columns 2]`; @2 is a level of
    detail."""
    views = option("--sheet")
    if not views:
        return
    views = ["front34", "rear34", "side", "front"] if views is True else views.split(",")
    tile = tuple(int(v) for v in (option("--tile") or "960x620").split("x"))
    sheet(
        slug, contract, views, option("--name") or "sheet", tile, int(option("--samples") or 40),
        int(option("--columns") or 2), "--chrome" in sys.argv,
    )
