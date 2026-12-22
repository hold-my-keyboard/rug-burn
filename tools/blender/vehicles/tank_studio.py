# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Preview pictures of the tanks, with stand-ins for what is built elsewhere: tracks, wheels and a gun.

The stand-ins are only there to judge proportions and clearances. They are added after the export and never
end up in the model. `VIEWS=front,face tools/game model vehicles/thimble --preview` picks views, `GHOSTS=0` hides
the stand-ins, `LEVEL=2` shows a level of detail, `HIDE=Part_Hood,Turret` takes nodes away.
"""

import math
import os

import bpy
import numpy as np
from mathutils import Vector

import toylib as tk
from tank_geo import box, cylinder, facing, fillet, join, lathe, matrix
from tank_node import Node

# Eye direction, distance as a share of the model size, target (as a share of the half size), focal length.
VIEWS = {
    "front": ((-0.75, 1.15, 0.55), 2.3, (0, 0, 0), 70),
    "rear": ((0.8, -1.15, 0.6), 2.3, (0, 0, 0), 70),
    "side": ((-1.4, 0.0, 0.16), 2.3, (0, 0, 0), 70),
    "top": ((0.0, 0.01, 1.6), 2.3, (0, 0, 0), 70),
    "nose": ((0.0, 1.4, 0.2), 2.3, (0, 0, 0), 80),
    "tail": ((0.0, -1.4, 0.35), 2.3, (0, 0, 0), 80),
    "low": ((-0.8, 1.1, 0.06), 2.3, (0, 0, 0), 70),
    "under": ((-0.5, 0.5, -1.0), 2.3, (0, 0, 0), 70),
    "chase": ((0.12, -1.3, 0.62), 2.0, (0, 0.1, 0.1), 50),
}


def belt_line(spec):
    """Middle line of the track belt in (y, z), roughly as `asset_gen::wheels` lays it."""
    wheels = [w for w in spec["wheels"] if w["pos"].x > 0]
    r = wheels[0]["radius"] - 0.06
    ys = [w["pos"].y for w in wheels]
    hub_y, hub_z = spec["hub"]
    end = 0.46
    return fillet(
        [(max(ys) + 0.1, 0.06), (hub_y + 0.02, hub_z - end * 0.6), (hub_y + end, hub_z), (hub_y + 0.1, hub_z + end),
         (0, hub_z + end - 0.07), (-hub_y - 0.1, hub_z + end), (-hub_y - end, hub_z),
         (-hub_y - 0.02, hub_z - end * 0.6), (min(ys) - 0.1, 0.06)],
        [r, 0.4, 0.45, 0.4, 3.0, 0.4, 0.45, 0.4, r], steps=6, closed=True,
    )


def ghosts(spec, scale):
    """Tracks, wheels and a simple cannon."""
    node = Node("Ghost", at=(0, 0, 0))
    side = max(abs(w["pos"].x) for w in spec["wheels"])
    width = spec["wheels"][0]["width"]
    line = [np.array(p) for p in belt_line(spec)]
    points = [(side, p[0], p[1]) for p in line]
    length = sum(math.dist(a, b) for a, b in zip(points, points[1:] + points[:1]))
    count = int(length / 0.34)
    s = np.concatenate(([0.0], np.cumsum([math.dist(a, b) for a, b in zip(points, points[1:] + points[:1])])))
    closed = np.array(points + points[:1])
    link = join([box(width, 0.27, 0.07, 0.02, 1), box(width * 0.92, 0.09, 0.06, 0.02, 1).at(0, 0, -0.05), box(0.09, 0.1, 0.14, 0.02, 1).at(0, 0, 0.09)])
    for k in range(count):
        t = [(k + d) * s[-1] / count for d in (0.0, 0.3)]
        a, b = (np.array([np.interp(x % s[-1], s, closed[:, i]) for i in range(3)]) for x in t)
        along = Vector(b - a).normalized()
        out = Vector((1, 0, 0)).cross(along)
        m = facing(a, -out if out.dot(Vector((0, -a[1], 0.75 - a[2]))) > 0 else out, up=along)
        node.add("TireRubber", link, m)
    for w in spec["wheels"]:
        if w["pos"].x < 0:
            continue
        r = w["radius"] - 0.1
        for dx in (-0.26, 0.26):
            node.add("TireRubber", cylinder(r, 0.28, 32, 0.04), matrix(w["pos"] + Vector((dx, 0, 0)), (0, 90, 0)))
            node.add("BodyPaint", cylinder(r * 0.72, 0.31, 32, 0.02), matrix(w["pos"] + Vector((dx, 0, 0)), (0, 90, 0)))
    hub_y, hub_z = spec["hub"]
    for y in (hub_y, -hub_y):
        node.add("ZincAlloy", cylinder(0.36, width * 0.8, 32, 0.03), matrix((side, y, hub_z), (0, 90, 0)))
    node.mirror()
    node.build(levels=1)

    gun = Node("GhostGun", at=(0, 0, 0))
    at = spec["primary_mount"]
    gun.add("Gunmetal", cylinder(0.5 * scale, 0.16 * scale, 40, 0.03), at + Vector((0, 0, 0.08 * scale)))
    gun.add("ZincAlloy", box(0.62 * scale, 0.9 * scale, 0.5 * scale, 0.05), at + Vector((0, -0.15 * scale, 0.42 * scale)))
    barrel = lathe([(0.2, -0.3), (0.22, 0.0), (0.2, 0.3), (0.16, 0.5), (0.15, 1.25), (0.21, 1.27), (0.21, 1.6), (0.12, 1.6), (0.11, 1.2)], 28)
    gun.add("Gunmetal", barrel, facing(at + Vector((0, 0, 0.45 * scale)), (0, 1, 0)) @ matrix(scale=scale))
    gun.build(levels=1)


def shoot(name, spec, extra=None):
    """Renders the chosen views to captures/models/vehicles/<name>_<view>.png. `extra` adds close-ups:
    view name -> (eye, target, focal length)."""
    scene = bpy.context.scene
    level = os.environ.get("LEVEL", "0")
    hide = [h for h in os.environ.get("HIDE", "").split(",") if h]
    for obj in list(scene.objects):
        if obj.type == "MESH":
            stem, _, lod = obj.name.partition("_LOD")
            obj.hide_render = lod.split(".")[0] != level or any(stem.startswith(h) for h in hide)
    if os.environ.get("GHOSTS", "1") != "0":
        ghosts(spec, spec["mount_scale"])
    size = Vector(spec["size"])
    reach = size.length
    center = Vector((0, 0, size.y * 0.42))
    _set(scene, center, reach)

    camera = bpy.data.objects.new("Eye", bpy.data.cameras.new("Eye"))
    scene.collection.objects.link(camera)
    camera.data.clip_start, camera.data.clip_end = 0.05, 500
    scene.camera = camera
    folder = os.path.join(tk.ROOT, "captures", "models", "vehicles")
    os.makedirs(folder, exist_ok=True)
    chosen = os.environ.get("VIEWS", "front,rear,side,top").split(",")
    for view in chosen:
        if extra and view in extra:
            eye, target, lens = extra[view]
            eye, target = Vector(eye), Vector(target)
        elif view in VIEWS:
            direction, share, shift, lens = VIEWS[view]
            target = center + Vector((shift[0] * size.x, shift[1] * size.z, shift[2] * size.y)) / 2
            eye = target + Vector(direction).normalized() * reach * share * lens / 70
        else:
            print("no such view:", view, "- there are", sorted(list(VIEWS) + list(extra or {})))
            continue
        camera.data.lens = lens
        camera.location = eye
        camera.rotation_euler = (target - eye).to_track_quat("-Z", "Y").to_euler()
        bpy.data.objects["Ground"].hide_render = eye.z < 0
        path = os.path.join(folder, f"{name}_{view}.png")
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        print("preview", path)


def _set(scene, center, reach):
    """Floor, three soft lights and a room to reflect."""
    s = reach * 12
    ground = tk.add_object("Ground", bpy.data.meshes.new("Ground"))
    ground.data.from_pydata([(-s, -s, 0), (s, -s, 0), (s, s, 0), (-s, s, 0)], [], [(0, 1, 2, 3)])
    m = bpy.data.materials.new("Ground")
    m.use_nodes = True
    node = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    node.inputs["Base Color"].default_value = (0.2, 0.17, 0.14, 1)
    node.inputs["Roughness"].default_value = 0.4
    ground.data.materials.append(m)
    for at, power, width in (((-1.4, 1.2, 1.7), 1.0, 1.0), ((1.8, 0.4, 1.1), 0.5, 0.7), ((0.3, -1.9, 1.4), 0.9, 0.9)):
        light = bpy.data.lights.new("Soft", "AREA")
        light.energy = 26 * power * reach * reach
        light.size = width * reach
        lamp = bpy.data.objects.new("Soft", light)
        scene.collection.objects.link(lamp)
        lamp.location = center + Vector(at) * reach
        lamp.rotation_euler = (center - lamp.location).to_track_quat("-Z", "Y").to_euler()
    world = bpy.data.worlds.new("Room")
    world.use_nodes = True
    back = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    back.inputs["Color"].default_value = (0.14, 0.15, 0.17, 1)
    scene.world = world

    tk.use_one_card(scene)
    scene.cycles.samples = int(os.environ.get("SAMPLES", "64"))
    scene.cycles.use_denoising = True
    size = os.environ.get("SIZE", "1400x940").split("x")
    scene.render.resolution_x, scene.render.resolution_y = int(size[0]), int(size[1])
    scene.view_settings.view_transform = "AgX"
