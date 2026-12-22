# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The view out of the bedroom window: gardens, trees and roofs on a sunny afternoon.

Renders assets/textures/window_view.png, linear light where 1.0 is the brightest cloud. The game shows it on
a big curved screen some metres behind the window, so it moves against the frame like a real view.

    tools/game model room/window_view [--size 2048] [--samples 192] [--out FILE]
"""
import argparse
import math
import os
import random
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

ROOT = Path(__file__).resolve().parents[3]
# The graphics card when GAME_GPU does not name one.
SPARE_CARD = "3090 Ti"
rng = random.Random(64)


def options():
    own = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    p = argparse.ArgumentParser()
    p.add_argument("--size", type=int, default=2048)
    p.add_argument("--samples", type=int, default=192)
    p.add_argument("--out", type=Path, default=ROOT / "assets/textures/window_view.png")
    return p.parse_args(own)


def linear(code):
    c = [int(code[i : i + 2], 16) / 255 for i in (0, 2, 4)]
    return [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c] + [1.0]


def material(name, color, rough=0.8, noise_scale=0.0, second=None, bump=0.0, through=0.0):
    """A diffuse surface with a second colour in blotches; `through` lets light shine through, for leaves."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    b = n["Principled BSDF"]
    b.inputs["Roughness"].default_value = rough
    b.inputs["Base Color"].default_value = linear(color)
    base = None
    if noise_scale:
        t = n.new("ShaderNodeTexNoise")
        t.inputs["Scale"].default_value = noise_scale
        t.inputs["Detail"].default_value = 8
        ramp = n.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[1].position = 0.35, 0.65
        ramp.color_ramp.elements[0].color, ramp.color_ramp.elements[1].color = linear(color), linear(second or color)
        where = n.new("ShaderNodeNewGeometry")
        l.new(where.outputs["Position"], t.inputs["Vector"])
        l.new(t.outputs["Fac"], ramp.inputs["Fac"])
        l.new(ramp.outputs["Color"], b.inputs["Base Color"])
        base = ramp.outputs["Color"]
        if bump:
            k = n.new("ShaderNodeBump")
            k.inputs["Strength"].default_value = bump
            l.new(t.outputs["Fac"], k.inputs["Height"])
            l.new(k.outputs["Normal"], b.inputs["Normal"])
    if through:
        t = n.new("ShaderNodeBsdfTranslucent")
        t.inputs["Color"].default_value = [c * 1.6 for c in linear(second or color)[:3]] + [1]
        if base:
            l.new(base, t.inputs["Color"])
        mix = n.new("ShaderNodeMixShader")
        mix.inputs["Fac"].default_value = through
        l.new(b.outputs[0], mix.inputs[1])
        l.new(t.outputs[0], mix.inputs[2])
        l.new(mix.outputs[0], n["Material Output"].inputs["Surface"])
    return m


def add(name, verts, faces, mat, smooth=False):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.materials.append(mat)
    if smooth:
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    ob = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def box(name, low, high, mat, bevel=0.0):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1)
    size = Vector(high) - Vector(low)
    bmesh.ops.transform(bm, matrix=Matrix.Translation((Vector(low) + Vector(high)) / 2) @ Matrix.Diagonal((*size, 1)), verts=bm.verts)
    if bevel:
        bmesh.ops.bevel(bm, geom=bm.edges, offset=bevel, segments=2, affect="EDGES")
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(mat)
    ob = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def tree(name, height, spread, leaf, bark, leaves, size, seed):
    """Trunk with branches, and a crown of real leaves in clumps, as one mesh with two materials."""
    r = random.Random(seed)
    verts, faces, mats = [], [], []

    def limb(a, b, ra, rb, sides=7):
        axis = (b - a).normalized()
        u = axis.orthogonal().normalized()
        v = axis.cross(u)
        start = len(verts)
        for p, rad in ((a, ra), (b, rb)):
            for i in range(sides):
                t = math.tau * i / sides
                verts.append(p + (u * math.cos(t) + v * math.sin(t)) * rad)
        for i in range(sides):
            j = (i + 1) % sides
            faces.append((start + i, start + j, start + sides + j, start + sides + i))
            mats.append(1)

    top = Vector((0, 0, height * 0.62))
    limb(Vector((0, 0, 0)), top, height * 0.028, height * 0.014)
    clumps = []
    for i in range(46):
        # Clumps fill an egg that is widest a third of the way up.
        t = r.random()
        z = height * (0.30 + 0.70 * t)
        wide = spread * math.sin(math.pi * min(1.0, 0.16 + 0.86 * t)) ** 0.75
        a, q = r.uniform(0, math.tau), math.sqrt(r.uniform(0.12, 1.0))
        p = Vector((math.cos(a) * wide * q, math.sin(a) * wide * q, z))
        clumps.append((p, spread * r.uniform(0.22, 0.42)))
        limb(Vector((0, 0, height * r.uniform(0.25, 0.6))), p, height * 0.008, height * 0.002, 5)
    for i in range(leaves):
        c, rad = clumps[i % len(clumps)]
        d = Vector((r.gauss(0, 1), r.gauss(0, 1), r.gauss(0, 0.8)))
        d.normalize()
        p = c + d * rad * r.uniform(0.55, 1.0) ** 0.5
        # Leaves hang a little and face outwards more often than not.
        n = (d + Vector((r.gauss(0, 0.6), r.gauss(0, 0.6), r.gauss(0.4, 0.6)))).normalized()
        u = n.orthogonal().normalized()
        u.rotate(Matrix.Rotation(r.uniform(0, math.tau), 3, n))
        v = n.cross(u)
        s = size * r.uniform(0.6, 1.25)
        start = len(verts)
        verts.extend((p - u * s, p - v * s * 0.45 + n * s * 0.12, p + u * s, p + v * s * 0.45 + n * s * 0.12))
        faces.append((start, start + 1, start + 2, start + 3))
        mats.append(0)
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(v) for v in verts], [], faces)
    mesh.materials.append(leaf)
    mesh.materials.append(bark)
    mesh.polygons.foreach_set("material_index", mats)
    return mesh


def put(mesh, at, turn=0.0, scale=1.0):
    ob = bpy.data.objects.new(mesh.name, mesh)
    ob.location, ob.rotation_euler, ob.scale = at, (0, 0, turn), (scale, scale, scale * rng.uniform(0.92, 1.1))
    bpy.context.scene.collection.objects.link(ob)


def house(at, turn, wide, deep, wall_height, roof_height, wall, roof, white, glass, dark):
    parts = []
    parts.append(box("walls", (-wide / 2, -deep / 2, 0), (wide / 2, deep / 2, wall_height), wall))
    e, o = 0.45, 0.35
    x, y, z = wide / 2 + o, deep / 2 + e, wall_height - 0.12
    roof_verts = []
    for lift in (0.0, 0.22):
        roof_verts += [(-x, -y, z + lift), (x, -y, z + lift), (x, 0, z + roof_height + lift), (-x, 0, z + roof_height + lift), (-x, y, z + lift), (x, y, z + lift)]
    parts.append(add("roof", roof_verts, [(6, 7, 8, 9), (9, 8, 11, 10), (0, 3, 2, 1), (3, 4, 5, 2), (0, 1, 7, 6), (5, 4, 10, 11), (1, 2, 8, 7), (2, 5, 11, 8), (3, 0, 6, 9), (4, 3, 9, 10)], roof))
    for side in (-1, 1):
        s = side * wide / 2
        parts.append(add("gable", [(s, -deep / 2, wall_height), (s, deep / 2, wall_height), (s, 0, wall_height + roof_height - 0.1)], [(0, 1, 2)], wall))
    parts.append(box("chimney", (wide * 0.22, 0.4, wall_height + roof_height * 0.4), (wide * 0.22 + 0.9, 1.2, wall_height + roof_height + 0.9), dark, 0.04))
    # Windows towards us (-Y) and at the gable, with white frames and sills.
    rows = [1.0] if wall_height < 4 else [1.0, 3.8]
    for z0 in rows:
        n = max(2, int(wide // 2.8))
        for i in range(n):
            cx = -wide / 2 + wide * (i + 0.5) / n
            parts.append(box("frame", (cx - 0.68, -deep / 2 - 0.07, z0 - 0.08), (cx + 0.68, -deep / 2 + 0.02, z0 + 1.52), white, 0.02))
            for k in (0, 1):
                left = cx - 0.58 + k * 0.60
                parts.append(box("glass", (left, -deep / 2 - 0.09, z0 + 0.04), (left + 0.56, -deep / 2 - 0.03, z0 + 1.42), glass))
            parts.append(box("sill", (cx - 0.78, -deep / 2 - 0.2, z0 - 0.16), (cx + 0.78, -deep / 2, z0 - 0.07), white, 0.02))
    parts.append(box("gutter", (-x, -y - 0.1, z - 0.02), (x, -y + 0.04, z + 0.12), white, 0.03))
    where = Matrix.Translation(at) @ Matrix.Rotation(turn, 4, "Z")
    for ob in parts:
        ob.matrix_world = where


def sky(scene):
    """Afternoon sky with fair weather clouds painted into it."""
    w = bpy.data.worlds.new("sky")
    scene.world = w
    w.use_nodes = True
    n, l = w.node_tree.nodes, w.node_tree.links
    n.clear()
    out, back = n.new("ShaderNodeOutputWorld"), n.new("ShaderNodeBackground")
    co = n.new("ShaderNodeTexCoord")
    sep = n.new("ShaderNodeSeparateXYZ")
    l.new(co.outputs["Generated"], sep.inputs[0])
    up = n.new("ShaderNodeValToRGB")
    e = up.color_ramp.elements
    e[0].position, e[0].color = 0.0, (0.62, 0.72, 0.80, 1)
    e[1].position, e[1].color = 0.62, (0.075, 0.20, 0.52, 1)
    mid = e.new(0.16)
    mid.color = (0.27, 0.47, 0.74, 1)
    l.new(sep.outputs["Z"], up.inputs["Fac"])
    # Clouds live on a flat layer: project the direction onto it.
    flat = n.new("ShaderNodeCombineXYZ")
    for axis in "XY":
        d = n.new("ShaderNodeMath")
        d.operation = "DIVIDE"
        a = n.new("ShaderNodeMath")
        a.operation = "ADD"
        a.inputs[1].default_value = 0.13
        l.new(sep.outputs["Z"], a.inputs[0])
        l.new(sep.outputs[axis], d.inputs[0])
        l.new(a.outputs[0], d.inputs[1])
        l.new(d.outputs[0], flat.inputs[axis])

    def cloud(shift):
        m = n.new("ShaderNodeMapping")
        m.inputs["Location"].default_value = (3.1 + shift[0], 1.7 + shift[1], 0)
        l.new(flat.outputs[0], m.inputs["Vector"])
        t = n.new("ShaderNodeTexNoise")
        t.inputs["Scale"].default_value = 0.95
        t.inputs["Detail"].default_value = 12
        t.inputs["Roughness"].default_value = 0.56
        l.new(m.outputs[0], t.inputs["Vector"])
        r = n.new("ShaderNodeValToRGB")
        r.color_ramp.elements[0].position, r.color_ramp.elements[1].position = 0.50, 0.66
        r.color_ramp.interpolation = "EASE"
        l.new(t.outputs["Fac"], r.inputs["Fac"])
        return r.outputs["Color"]

    here, towards_sun = cloud((0, 0)), cloud((0.10, 0.16))
    lit = n.new("ShaderNodeMix")
    lit.data_type = "RGBA"
    lit.inputs["A"].default_value = (1.0, 0.985, 0.95, 1)
    lit.inputs["B"].default_value = (0.52, 0.58, 0.68, 1)
    l.new(towards_sun, lit.inputs["Factor"])
    mix = n.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    l.new(here, mix.inputs["Factor"])
    l.new(up.outputs["Color"], mix.inputs["A"])
    l.new(lit.outputs["Result"], mix.inputs["B"])
    l.new(mix.outputs["Result"], back.inputs["Color"])
    back.inputs["Strength"].default_value = 1.0
    l.new(back.outputs[0], out.inputs[0])


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    sky(s)

    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy, sun.angle, sun.color = 5.2, 0.012, (1.0, 0.90, 0.74)
    ob = bpy.data.objects.new("sun", sun)
    # As in the room: the light travels to the left, down and towards us (game -X, -Y, +Z).
    ob.rotation_euler = Vector((-0.42, -0.66, -0.62)).to_track_quat("-Z", "Y").to_euler()
    s.collection.objects.link(ob)

    lawn = material("lawn", "4f7a2c", 0.95, 1.4, "7fa03f", 0.5)
    meadow = material("meadow", "6d8f45", 0.95, 0.12, "92a659", 0.2)
    road = material("road", "6c6a68", 0.9, 3.0, "7c7a76")
    path = material("path", "b9a68a", 0.9, 2.0, "a8947a")
    wood = material("wood", "a5764a", 0.7, 5.0, "8a5f3a", 0.3)
    bark = material("bark", "5b4636", 0.9, 8.0, "443428", 0.6)
    roof_a = material("roof red", "9c4a34", 0.75, 9.0, "7f3b2b", 0.5)
    roof_b = material("roof grey", "5b6068", 0.7, 9.0, "484d55", 0.5)
    plaster = material("plaster", "f0e3c4", 0.9, 1.0, "e6d6b2")
    siding = material("siding", "b9cfd8", 0.7, 1.0, "acc3cd")
    brick = material("brick", "b0664c", 0.85, 7.0, "99543d", 0.4)
    white = material("white", "f4f1ea", 0.5)
    glass = material("glass", "2c3d4a", 0.05)
    greens = [
        material("maple", "5c8f2e", 0.55, 0.5, "86b03c", 0, 0.55),
        material("birch", "7ba53d", 0.5, 0.6, "a9c456", 0, 0.6),
        material("oak", "3f6f29", 0.6, 0.4, "5d8a35", 0, 0.45),
        material("copper", "7a3f34", 0.55, 0.5, "9a5540", 0, 0.5),
    ]

    # Ground: our garden, the neighbours', a street, and hills far away.
    grid, size = 120, 420.0
    verts, faces = [], []
    for j in range(grid + 1):
        for i in range(grid + 1):
            x, y = (i / grid - 0.5) * size, j / grid * size - 6
            hill = max(0.0, (y - 120) / 260) ** 1.5 * 42 * (0.7 + 0.5 * noise.noise(Vector((x * 0.012, y * 0.010, 3))))
            verts.append((x, y, hill + 0.12 * noise.noise(Vector((x * 0.2, y * 0.2, 0)))))
    for j in range(grid):
        for i in range(grid):
            a = j * (grid + 1) + i
            faces.append((a, a + 1, a + grid + 2, a + grid + 1))
    add("ground", verts, faces, meadow, True)
    add("garden", [(-16, -4, 0.14), (16, -4, 0.14), (16, 17.4, 0.14), (-16, 17.4, 0.14)], [(0, 1, 2, 3)], lawn)
    add("street", [(-200, 40, 0.2), (200, 44, 0.2), (200, 51, 0.2), (-200, 47, 0.2)], [(0, 1, 2, 3)], road)
    for i in range(9):
        a = Vector((3.2 + math.sin(i * 0.8) * 0.9, 1.0 + i * 1.8, 0.16))
        add("slab", [tuple(a + Vector(c)) for c in ((-0.6, -0.55, 0), (0.6, -0.5, 0), (0.55, 0.55, 0), (-0.55, 0.5, 0))], [(0, 1, 2, 3)], path)

    # Fence around our garden.
    for i in range(130):
        x = -16 + i * 0.25
        h = 1.55 + 0.05 * math.sin(i * 1.9)
        box("plank", (x, 17.4, 0.1), (x + 0.2, 17.45, h), wood)
    for z in (0.5, 1.2):
        box("rail", (-16, 17.45, z), (16.5, 17.52, z + 0.1), wood)

    house(Vector((-15, 31, 0.1)), 0.10, 11, 8.5, 5.4, 3.6, plaster, roof_a, white, glass, brick)
    house(Vector((9.5, 34, 0.1)), -0.16, 10, 8, 5.2, 3.9, siding, roof_b, white, glass, brick)
    house(Vector((29, 33, 0.1)), -0.32, 11, 8, 3.2, 3.4, brick, roof_a, white, glass, plaster)
    for i in range(9):
        colours = (plaster, siding, brick)
        house(Vector((-82 + i * 21 + rng.uniform(-3, 3), 62 + rng.uniform(-3, 6), 0.2)), rng.uniform(-0.2, 0.2), 11, 8, 4.6, 3.6, colours[i % 3], (roof_b, roof_a)[i % 2], white, glass, brick)

    kinds = [tree("maple", 9.5, 3.3, greens[0], bark, 26000, 0.15, 1), tree("birch", 11, 2.4, greens[1], bark, 22000, 0.11, 2),
             tree("oak", 10.5, 4.2, greens[2], bark, 30000, 0.16, 3), tree("copper", 9.0, 3.4, greens[3], bark, 24000, 0.15, 4)]
    # The ones that make the picture: a birch close by at the left, a maple at the right.
    put(kinds[1], (-5.6, 9.0, 0.1), 0.4, 0.92)
    put(kinds[0], (8.4, 14.2, 0.1), 2.1, 0.86)
    put(kinds[2], (-2.6, 27.5, 0.1), 1.0, 0.80)
    put(kinds[3], (20.0, 25.0, 0.1), 0.3, 0.88)
    put(kinds[2], (-26, 22.0, 0.1), 2.6, 0.95)
    for i in range(26):
        put(kinds[rng.choice((0, 1, 2, 2, 0, 3))], (-96 + i * 7.6 + rng.uniform(-2, 2), rng.choice((38.0, 55.5, 74.0)) + rng.uniform(-1, 1), 0.1), rng.uniform(0, 6), rng.uniform(0.7, 1.05))
    for i in range(150):
        x, y = rng.uniform(-190, 190), rng.uniform(95, 330)
        hill = max(0.0, (y - 120) / 260) ** 1.5 * 42 * (0.7 + 0.5 * noise.noise(Vector((x * 0.012, y * 0.010, 3))))
        put(kinds[rng.choice((0, 2, 2, 1))], (x, y, hill - 0.3), rng.uniform(0, 6), rng.uniform(0.9, 1.5))
    # Bushes along the fence.
    bush = tree("bush", 1.9, 1.2, greens[2], bark, 7000, 0.07, 9)
    for i in range(17):
        put(bush, (-15.5 + i * 1.95 + rng.uniform(-0.4, 0.4), 16.4 + rng.uniform(-0.4, 0.3), 0.0), rng.uniform(0, 6), rng.uniform(0.7, 1.15))
    return s


def render(s, o):
    cam = bpy.data.cameras.new("cam")
    ob = bpy.data.objects.new("cam", cam)
    # Upstairs window, seen from inside the room: a wide view with the horizon in the lower third.
    ob.location = (0, -2.5, 4.3)
    ob.rotation_euler = (math.radians(90), 0, 0)
    cam.sensor_fit = "HORIZONTAL"
    cam.lens_unit, cam.angle, cam.shift_y, cam.clip_end = "FOV", math.radians(84), 0.17, 2000
    s.collection.objects.link(ob)
    s.camera = ob
    s.render.engine = "CYCLES"
    c = s.cycles
    c.samples, c.use_denoising, c.max_bounces, c.transparent_max_bounces = o.samples, True, 6, 8
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "OPTIX"
    prefs.get_devices()
    # One card, the one named in GAME_GPU (tools/game reads it from .dev-env). Never the processor: Cycles would take all of
    # it for minutes.
    wanted = os.environ.get("GAME_GPU") or SPARE_CARD
    for d in prefs.devices:
        d.use = d.type == "OPTIX" and wanted.lower() in d.name.lower()
    if not any(d.use for d in prefs.devices):
        raise SystemExit(f"no picture: no graphics card with '{wanted}' in its name, set GAME_GPU")
    c.device = "GPU"
    s.render.resolution_x, s.render.resolution_y = o.size, o.size * 3 // 4
    s.view_settings.view_transform, s.view_settings.look = "Standard", "None"
    s.view_settings.exposure = -0.15
    s.render.image_settings.file_format, s.render.image_settings.color_depth = "PNG", "8"
    s.render.image_settings.color_mode = "RGB"
    o.out.parent.mkdir(parents=True, exist_ok=True)
    s.render.filepath = str(o.out)
    bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    o = options()
    render(build(), o)
    print("wrote", o.out)
