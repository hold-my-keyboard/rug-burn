# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Looks at a finished crawler `.glb` the way the game shows it: wheels on, axles moved, struts aimed.

    blender -b --python tools/blender/vehicles/crawler_look.py -- big_gulch front rear low:0.9,-0.3,0,0,20

Every argument after the slug is a view. A state may follow the view: compression of the wheels
front left, front right, rear left, rear right and the steering angle in degrees. Further words:
`bare` (no wheels), `chrome` (mirror paint, shows dents), `clear` (one sees through the windows), `lod2`,
`no:Part_Hood` (part is gone), `test` (measure clearances instead of drawing). A view
`@x,y,z/dx,dy,dz/distance` looks at a point from a direction. Pictures land in captures/models/vehicles/.
They are drawn on one graphics card, the spare one; GAME_GPU=<part of its name> chooses another.
"""

import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE)]

import bpy  # noqa: E402
from mathutils import Matrix, Vector  # noqa: E402
from mathutils.bvhtree import BVHTree  # noqa: E402

import toylib as tk  # noqa: E402
from crawler_kit import Kit  # noqa: E402

OUT = os.path.join(tk.ROOT, "captures", "models", "vehicles")

# name: (direction from the target to the eye, distance, target, lens in mm)
VIEWS = {
    "front": ((-0.75, 1.15, 0.42), 25, (0, 0.1, 2.0), 70),
    "rear": ((0.8, -1.15, 0.5), 25, (0, -0.1, 2.0), 70),
    "side": ((1.4, 0.0, 0.08), 25, (0, 0, 2.05), 70),
    "nose": ((0.0, 1.4, 0.1), 22, (0, 0, 2.1), 70),
    "tail": ((0.0, -1.4, 0.16), 22, (0, 0, 2.1), 70),
    "top": ((0.0, -0.05, 1.6), 25, (0, 0, 2), 70),
    "low": ((-0.9, 1.1, 0.02), 22, (0, 0.2, 1.75), 60),
    "chase": ((0.12, -1.3, 0.62), 17, (0, 0.6, 2.4), 40),
    "under": ((-0.35, 0.6, -1.0), 24, (0, 0, 1.6), 70),
    "belly": ((-1.2, 0.9, -0.12), 17, (0, 0.6, 1.5), 60),
    "face": ((-0.5, 1.2, 0.18), 12, (0, 2.6, 2.6), 70),
    "engine": ((-0.7, 0.75, 0.95), 11, (0, 2.4, 3.1), 70),
    "cabin": ((-1.2, 0.35, 0.35), 10, (0, 0.2, 3.3), 60),
    "bed": ((0.55, -0.9, 0.9), 12, (0, -2.1, 3.0), 70),
    "wheelhouse": ((1.2, 0.9, 0.0), 10, (0.8, 2.2, 1.9), 60),
    "axle": ((0.5, -1.2, -0.05), 12, (0, -2.0, 1.7), 60),
    "roof": ((-0.5, -0.8, 0.8), 13, (0, -0.1, 3.9), 70),
    "flank": ((1.3, -0.35, 0.3), 12, (1.2, -0.5, 2.9), 70),
}


def load(slug):
    tk.start()
    bpy.ops.import_scene.gltf(filepath=os.path.join(tk.MODELS, "vehicles", slug + ".glb"))
    preview = {}
    for m in list(bpy.data.materials):
        name = m.name.split(".")[0]
        slot, _, color = name.partition("#")
        preview[m] = (slot, "#" + color if color else None)
        m.name = "import " + m.name
    for obj in bpy.data.objects:
        if obj.type == "MESH":
            for slot in obj.material_slots:
                slot.material = tk.material(*preview[slot.material])


def tyre(radius, width):
    """A stand-in knobbly on a plain rim, axis along X."""
    k = Kit()
    w = width / 2
    k.lathe([(radius * 0.6, -w * 0.8), (radius * 0.72, -w), (radius * 0.9, -w), (radius * 0.965, -w * 0.72),
             (radius * 0.965, w * 0.72), (radius * 0.9, w), (radius * 0.72, w), (radius * 0.6, w * 0.8)],
            "TireRubber", axis="X", sides=48, cap=False)
    for i in range(22):
        a = math.tau * i / 22
        for side in (-1, 1):
            b = a + side * math.tau / 88
            at = (side * w * 0.5, radius * 0.962 * math.cos(b), radius * 0.962 * math.sin(b))
            k.box(at, (w * 0.86, radius * 0.17, radius * 0.076), "TireRubber", bevel=0.03, turn=(math.degrees(b) - 90, 0, 0))
    k.lathe([(radius * 0.6, -w * 0.8), (radius * 0.55, -w * 0.72), (radius * 0.52, 0), (radius * 0.55, w * 0.72),
             (radius * 0.6, w * 0.8)], "Chrome", axis="X", sides=40, cap=False)
    k.lathe([(radius * 0.54, w * 0.1), (radius * 0.2, w * 0.34), (radius * 0.2, w * 0.7), (0, w * 0.7)], "Chrome", axis="X",
            sides=32, cap=False)
    k.lathe([(radius * 0.54, w * 0.04), (radius * 0.2, w * 0.26), (0, w * 0.26)], "Chrome", axis="X", sides=32, cap=False)
    return k


def to_object(name, kit):
    parts = []
    for piece in kit.pieces():
        v, t, _ = piece.levels[0]
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(v, [], t)
        parts.append(tk.paint(tk.add_object(name, mesh), piece.slot, piece.color))
    obj = tk.join(name, parts)
    obj.data.set_sharp_from_angle(angle=math.radians(50))
    obj.data.polygons.foreach_set("use_smooth", [True] * len(obj.data.polygons))
    return obj


def pose(row, up, steer, wheels=True):
    """Moves wheels, axles and struts as the assembly code in the game does. Returns the wheel objects."""
    tyres = []
    for i, w in enumerate(row["wheels"]):
        at = Vector(w["pos"]) + Vector((0, 0, up[i]))
        side = 1 if w["pos"][0] > 0 else -1
        turn = Matrix.Rotation(-math.radians(steer * w["steer"]), 4, "Z")
        if wheels:
            obj = to_object(f"Wheel{i}_LOD0", tyre(w["radius"], w["width"]))
            obj.matrix_world = Matrix.Translation(at) @ turn @ Matrix.Diagonal((side, side, 1, 1))
            tyres.append(obj)
    moves = {}
    for letter, (left, right) in {"F": (0, 1), "R": (2, 3)}.items():
        track = row["wheels"][right]["pos"][0] - row["wheels"][left]["pos"][0]
        lift = Matrix.Translation((0, 0, (up[left] + up[right]) / 2))
        roll = Matrix.Rotation(-math.atan2(up[right] - up[left], track), 4, "Y")
        axles = [o for o in bpy.data.objects if o.name.startswith(f"Axle_{letter}")]
        for obj in axles:
            at = obj.matrix_world.translation.copy()
            moves[letter] = Matrix.Translation(at) @ lift @ roll @ Matrix.Translation(-at)
        for obj in axles:
            obj.matrix_world = moves[letter] @ obj.matrix_world
    struts = [o for o in bpy.data.objects if o.name.split("_")[0] in ("Shock", "Link", "Shaft") and "_LOD" in o.name
              and o.parent is None]
    ends = {o.name[: -len("_End")]: o.matrix_world.translation.copy() for o in bpy.data.objects if o.name.endswith("_End")}
    for obj in struts:
        stem = obj.name.split("_LOD")[0]
        letter = stem.split("_")[1][0]
        root = obj.matrix_world.translation.copy()
        goal = moves.get(letter, Matrix.Identity(4)) @ ends[stem]
        old, new = ends[stem] - root, goal - root
        aim = old.rotation_difference(new).to_matrix().to_4x4() @ obj.matrix_world.to_quaternion().to_matrix().to_4x4()
        children = [c for c in obj.children]
        obj.matrix_world = Matrix.Translation(root) @ aim @ Matrix.Diagonal((1, 1, new.length / old.length, 1))
        for child in children:
            if "_Upper" in child.name:
                child.matrix_world = Matrix.Translation(root) @ aim
            elif "_Lower" in child.name:
                child.matrix_world = Matrix.Translation(goal) @ aim
    bpy.context.view_layer.update()
    return tyres


def hits(a, b):
    def tree(obj):
        mesh = obj.data
        return BVHTree.FromPolygons([obj.matrix_world @ v.co for v in mesh.vertices], [p.vertices for p in mesh.polygons])

    return tree(a).overlap(tree(b))


def spot(a, pairs):
    """Middle of the touching triangles of `a`, to find the place."""
    mesh = a.data
    pts = [a.matrix_world @ mesh.polygons[i].center for i, _ in pairs]
    mid = sum(pts, Vector()) / len(pts)
    return "(%.2f, %.2f, %.2f)" % tuple(mid)


def test(slug, row):
    """Wheels against body and axles against body through the whole travel."""
    travel = row["wheels"][0]["travel"]
    lock = row["steer_degrees"]
    states = [("rest, straight", (0, 0, 0, 0), 0), ("rest, full lock", (0, 0, 0, 0), lock),
              ("rest, other lock", (0, 0, 0, 0), -lock), ("0.3 up, full lock", (0.3,) * 4, lock),
              ("half up, full lock", (travel / 2,) * 4, lock), ("full up, 8 degrees", (travel,) * 4, 8),
              ("full up, straight", (travel,) * 4, 0), ("left up, right down", (travel, -travel, travel, -travel), 0),
              ("crossed", (travel, -travel, -travel, travel), 0), ("hanging", (-travel,) * 4, 0)]
    for label, up, steer in states:
        load(slug)
        tyres = pose(row, up, steer)
        lod0 = [o for o in bpy.data.objects if o.name.endswith("_LOD0") and not o.name.startswith("Wheel")]
        fixed = [o for o in lod0 if o.name.startswith(("Body", "Part_", "Exhaust"))]
        moving = [o for o in lod0 if o.name.startswith("Axle_")]
        struts = [o for o in lod0 if o.name.startswith(("Shock_", "Link_", "Shaft_"))]
        found = []
        for a in tyres:
            for b in fixed + struts:
                pairs = hits(a, b)
                if pairs:
                    found.append(f"{a.name[:6]} x {b.name[:-5]} {len(pairs)} at {spot(a, pairs)}")
        for a in moving:
            for b in fixed:
                pairs = hits(a, b)
                if pairs:
                    found.append(f"{a.name[:-5]} x {b.name[:-5]} {len(pairs)} at {spot(a, pairs)}")
        print(f"{label:<20}", "clear" if not found else "; ".join(found))


def tint(slot, **inputs):
    shader = tk.material(slot).node_tree.nodes["Principled BSDF"]
    for name, value in inputs.items():
        shader.inputs[name.replace("_", " ")].default_value = value


def shoot(slug, views, row, options):
    os.makedirs(OUT, exist_ok=True)
    level = next((o[-1] for o in options if o.startswith("lod")), "0")
    gone = [o[3:] for o in options if o.startswith("no:")]
    posed = None
    for view in views:
        name, _, state = view.partition(":")
        numbers = [float(n) for n in state.split(",")] if state else [0] * 5
        if state != posed:
            load(slug)
            pose(row, numbers[:4], numbers[4] if len(numbers) > 4 else 0, "bare" not in options)
            posed = state
        for obj in bpy.data.objects:
            if obj.type == "MESH" and "_LOD" in obj.name:
                wheel = obj.name.startswith("Wheel")
                stem, lod = obj.name.split("_LOD")
                obj.hide_render = (not wheel and lod[0] != level) or stem in gone
        if "chrome" in options:
            tint("BodyPaint", Metallic=1.0, Roughness=0.03, Base_Color=(0.8, 0.8, 0.8, 1))
        if "clear" in options:
            tint("WindowTint", Alpha=0.35)
        if name.startswith("@"):
            at, way, far = name[1:].split("/")
            to_eye, distance = [float(n) for n in way.split(",")], float(far)
            target, lens = [float(n) for n in at.split(",")], 70
        else:
            to_eye, distance, target, lens = VIEWS[name]
        studio(Vector(target), Vector(to_eye).normalized() * distance, lens, to_eye[2] < -0.1)
        suffix = "".join("_" + o.replace("no:", "no") for o in options) + ("_" + state.replace(",", "_") if state else "")
        path = os.path.join(OUT, f"{slug}_{name.replace('/', '_')}{suffix}.png")
        bpy.context.scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        print("picture", path, flush=True)
        for obj in [o for o in bpy.data.objects if o.name.startswith("Studio")]:
            bpy.data.objects.remove(obj)


def studio(target, eye, lens, from_below):
    scene = bpy.context.scene
    floor = bpy.data.meshes.new("Floor")
    s = 200
    floor.from_pydata([(-s, -s, 0), (s, -s, 0), (s, s, 0), (-s, s, 0)], [], [(0, 1, 2, 3)])
    ground = tk.add_object("Studio_Floor", floor)
    ground.hide_render = from_below
    m = bpy.data.materials.new("Floor")
    m.use_nodes = True
    shader = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (0.24, 0.225, 0.21, 1)
    shader.inputs["Roughness"].default_value = 0.4
    floor.materials.append(m)
    lamps = [((-9, 9, 13), 5200, 9, 6), ((13, 2, 8), 1900, 3, 12), ((3, -14, 11), 3000, 10, 5), ((0, 1, 16), 1500, 5, 14)]
    if from_below:
        lamps.append(((-4, 6, -14), 2600, 12, 12))
    for at, power, w, d in lamps:
        light = bpy.data.lights.new("Lamp", "AREA")
        light.shape = "RECTANGLE"
        light.size, light.size_y, light.energy = w, d, power
        lamp = bpy.data.objects.new("Studio_Lamp", light)
        scene.collection.objects.link(lamp)
        lamp.location = at
        lamp.rotation_euler = (Vector((0, 0, 2)) - lamp.location).to_track_quat("-Z", "Y").to_euler()
    world = bpy.data.worlds.new("World")
    world.use_nodes = True
    back = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    back.inputs["Color"].default_value = (0.11, 0.12, 0.135, 1)
    scene.world = world
    camera = bpy.data.objects.new("Studio_Camera", bpy.data.cameras.new("Camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.data.lens = lens
    camera.data.clip_start, camera.data.clip_end = 0.1, 500
    camera.location = target + eye
    camera.rotation_euler = (target - camera.location).to_track_quat("-Z", "Y").to_euler()
    tk.use_one_card(scene)
    scene.cycles.samples = 32
    scene.cycles.use_denoising = True
    scene.render.resolution_x, scene.render.resolution_y = 1400, 940
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"


def main():
    slug, *words = sys.argv[sys.argv.index("--") + 1:]
    row = tk.contract(slug)
    options = [w for w in words if w in ("bare", "chrome", "clear") or w.startswith(("lod", "no:"))]
    views = [w for w in words if w.partition(":")[0] in VIEWS or w.startswith("@")]
    if views or "test" not in words:
        shoot(slug, views or ["front", "rear", "side"], row, options)
    if "test" in words:
        test(slug, row)


main()
