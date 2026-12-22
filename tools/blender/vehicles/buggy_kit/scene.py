# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Putting a buggy together: nodes, levels of detail, export, clearance check and studio pictures."""

import math
import os
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

import toylib as tk

from . import curves, mesher
from .mesher import Mesher, place

LEVELS = 4


class Vehicle:
    """The nodes of one shell. Every node has a build function that is run once per level of detail."""

    def __init__(self, slug):
        self.slug = slug
        self.contract = tk.contract(slug)
        self.nodes = []  # (name, builder, frame)
        self.sockets = []  # (name, parent, position)
        self.frames = {}
        self.objects = {}

    def add(self, name, builder, frame="middle"):
        """`builder(mesher)` fills a mesher in vehicle coordinates. `frame` is the node's origin: a point, a full
        matrix, or "middle" for the middle of its own box."""
        self.nodes.append((name, builder, frame))

    def end(self, name, parent, at):
        """The marker for the lower end of a strut, a child of the strut."""
        self.sockets.append((name, parent, np.asarray(at, dtype=float)))

    # ---- build -------------------------------------------------------------------------------

    def build(self, levels=range(LEVELS)):
        tk.start()
        table = {}
        seen = {}  # per node: the materials so far, with a place where each was used
        for level in levels:
            mesher.set_level(level)
            for name, builder, frame in self.nodes:
                m = Mesher(name)
                builder(m)
                if not m.pieces:
                    continue
                m.thin_out()
                places = seen.setdefault(name, {})
                for key in [k for k in places if k not in m.slots]:
                    m.keep_slot(*key, places[key])
                for piece in m.pieces:
                    places.setdefault(m.slots[piece.mat], piece.pos.mean(0))
                if name not in self.frames:
                    if isinstance(frame, str):
                        lo, hi = m.bounds()
                        frame = (lo + hi) / 2
                    frame = np.asarray(frame, dtype=float)
                    self.frames[name] = frame if frame.shape == (4, 4) else place(frame)
                self.objects[f"{name}_LOD{level}"] = m.build(f"{name}_LOD{level}", self.frames[name])
                table.setdefault(name, {})[level] = m.triangles()
        for name, parent, at in self.sockets:
            sock = tk.socket(name, Matrix(self.frames[parent].tolist()).inverted() @ Vector(at))
            sock.parent = self.objects[f"{parent}_LOD0"]
        mesher.set_level(0)
        bpy.context.view_layer.update()
        self.report(table)

    def report(self, table):
        total = {}
        for name, counts in table.items():
            print(f"MODEL {name:<22}" + "".join(f"{n:>8}" for n in counts.values()))
            for level, n in counts.items():
                total[level] = total.get(level, 0) + n
        first = max(total.get(0, 1), 1)
        print(f"MODEL {'all':<22}" + "".join(f"{n:>8}" for n in total.values()))
        print(f"MODEL {'share':<22}" + "".join(f"{100 * n / first:>7.0f}%" for n in total.values()))
        points = np.concatenate([
            np.array([o.matrix_world @ Vector(c) for c in o.bound_box]) for n, o in self.objects.items() if n.endswith("LOD0")
        ])
        lo, hi = points.min(0), points.max(0)
        w, h, length = self.contract["size"]
        print(f"MODEL box x {lo[0]:.2f}..{hi[0]:.2f}  y {lo[1]:.2f}..{hi[1]:.2f}  z {lo[2]:.2f}..{hi[2]:.2f}   (table: {w} wide, {length} long, {h} high)")

    def finish(self):
        """What a model script does at its end: export, check, and pictures when asked for."""
        tk.export(f"vehicles/{self.slug}")
        self.clearance()
        if tk.wants_preview():
            wanted = next((a.split("=")[1].split(",") for a in sys.argv if a.startswith("--views=")), None)
            self.pictures(wanted or list(VIEWS))

    # ---- clearance ---------------------------------------------------------------------------

    def clearance(self, margin=0.02):
        """Prints every fixed node that a tyre touches at rest, at full travel or at full lock."""
        fixed = {}
        for name, obj in self.objects.items():
            if name.endswith("_LOD0") and not name.startswith(("Arm_", "Shock_", "Link_", "Hub_", "Shaft_")):
                fixed[name] = _tree(obj)
        lock = self.contract["steer_degrees"]
        found = set()
        for i, w in enumerate(self.contract["wheels"]):
            turns = (0, lock * 0.5, lock, -lock * 0.5, -lock) if w["steer"] else (0,)
            for turn in turns:
                for share in (-1, 0, 0.5, 1):
                    lift = w["travel"] * share
                    tyre = Mesher("tyre")
                    r, half = w["radius"] + margin, w["width"] / 2 + margin
                    tyre.lathe([(r, -half), (r, half)], axis=(1, 0, 0), sides=48)
                    tyre.move(0, place(Vector(w["pos"]) + Vector((0, 0, lift)), rz=turn))
                    piece = tyre.pieces[0]
                    tree = BVHTree.FromPolygons([Vector(p) for p in piece.pos], piece.faces)
                    for name, other in fixed.items():
                        hits = other.overlap(tree)
                        if hits:
                            found.add((i, name, turn, share, len(hits)))
        for i, name, turn, share, hits in sorted(found):
            print(f"MODEL CLEARANCE wheel {i} touches {name} at {turn:.0f} degrees, travel {share}: {hits} faces")
        if not found:
            print("MODEL clearance: fine at every lock and travel")

    # ---- pictures ----------------------------------------------------------------------------

    def ghost_wheels(self, steer=0.0, lift=0.0):
        """Rough tyres and rims for the pictures only; the game brings its own."""
        made = []
        for w in self.contract["wheels"]:
            m = Mesher("ghost")
            r, h = w["radius"], w["width"] / 2
            m.lathe([(r * 0.6, -h * 0.8), (r * 0.72, -h), (r * 0.9, -h), (r * 0.97, -h * 0.8), (r * 0.99, 0), (r * 0.97, h * 0.8),
                     (r * 0.9, h), (r * 0.72, h), (r * 0.6, h * 0.8)], axis=(1, 0, 0), slot="TireRubber", closed=True)
            for k in range(22):
                a = curves.TAU * k / 22
                for side in (-1, 1):
                    spot = np.array([side * h * 0.45, 0, 0]) + np.array([0, math.cos(a + side * 0.07), math.sin(a + side * 0.07)]) * r * 0.985
                    m.plate(curves.rect(h * 0.75, r * 0.17, 0.01), r * 0.06, mesher.axis_matrix(spot, spot * (0, 1, 1), up=(1, 0, 0)) @ place(rz=90), "TireRubber")
            side = 1 if w["pos"][0] > 0 else -1
            m.lathe([(r * 0.62, -h * 0.85), (r * 0.62, h * 0.85), (r * 0.56, h * 0.85), (r * 0.5, h * 0.3), (r * 0.5, -h * 0.85)], axis=(side, 0, 0), slot="BrushedSteel", closed=True)
            m.lathe([(r * 0.51, h * 0.1), (r * 0.51, h * 0.3), (r * 0.2, h * 0.55), (0, h * 0.55), (0, h * 0.1)], axis=(side, 0, 0), slot="BrushedSteel")
            for k in range(5):
                a = curves.TAU * k / 5
                m.rod((side * h * 0.45, math.cos(a) * r * 0.13, math.sin(a) * r * 0.13), (side * h * 0.66, math.cos(a) * r * 0.13, math.sin(a) * r * 0.13), 0.03, "Chrome")
            m.move(0, place(Vector(w["pos"]) + Vector((0, 0, lift)), rz=steer * w["steer"]))
            made.append(m.build("ghost", np.eye(4)))
        return made

    def pictures(self, names, size=(1280, 860), samples=48, folder=None):
        scene = bpy.context.scene
        level = int(next((a.split("=")[1] for a in sys.argv if a.startswith("--level=")), "0"))
        hidden = next((a.split("=")[1].split(",") for a in sys.argv if a.startswith("--without=")), [])
        for name, obj in self.objects.items():
            stem, _, lod = name.rpartition("_LOD")
            obj.hide_render = lod != str(level) or any(stem.startswith(h) for h in hidden)
        wheels = [] if "--no-wheels" in sys.argv else self.ghost_wheels()
        floor = Mesher("floor")
        floor.plate(curves.rect(120, 120), 0.1, place((0, 0, -0.05)), "PineRaw", edge=0)
        ground = floor.build("floor", np.eye(4))
        node = next(n for n in bpy.data.materials["PineRaw"].node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        node.inputs["Base Color"].default_value = (0.22, 0.2, 0.18, 1)
        node.inputs["Roughness"].default_value = 0.35
        _see_through("WindowTint")
        for at, power, width in (((-7, 6, 8.5), 760, 5.5), ((8.5, 1.5, 5), 330, 4), ((1, -9, 7), 520, 5), ((0, 0, 11), 260, 9)):
            light = bpy.data.lights.new("softbox", "AREA")
            light.energy, light.size = power, width
            lamp = bpy.data.objects.new("softbox", light)
            scene.collection.objects.link(lamp)
            lamp.location = at
            lamp.rotation_euler = (Vector((0, 0, 1)) - lamp.location).to_track_quat("-Z", "Y").to_euler()
        lamp = bpy.data.objects.new("below", bpy.data.lights.new("below", "AREA"))
        lamp.data.energy, lamp.data.size = 420, 6
        lamp.location, lamp.rotation_euler = (3, -4, -7), (math.radians(180 - 32), 0, math.radians(35))
        scene.collection.objects.link(lamp)
        below = lamp
        world = bpy.data.worlds.new("studio")
        world.use_nodes = True
        back = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
        back.inputs["Color"].default_value = (0.1, 0.105, 0.115, 1)
        scene.world = world
        camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
        scene.collection.objects.link(camera)
        camera.data.clip_start, camera.data.clip_end = 0.05, 300
        scene.camera = camera
        _use_gpu(scene, samples)
        scene.render.resolution_x, scene.render.resolution_y = size
        scene.view_settings.view_transform = "AgX"
        folder = folder or os.path.join(tk.ROOT, "captures", "models", "vehicles")
        os.makedirs(folder, exist_ok=True)
        for name in names:
            target, distance, turn, rise, lens = VIEWS[name]
            a, e = math.radians(turn), math.radians(rise)
            eye = Vector((math.sin(a) * math.cos(e), math.cos(a) * math.cos(e), math.sin(e))) * distance + Vector(target)
            camera.data.lens = lens
            camera.location = eye
            camera.rotation_euler = (Vector(target) - eye).to_track_quat("-Z", "Y").to_euler()
            ground.hide_render = rise < 0
            below.hide_render = rise > 0
            scene.render.filepath = os.path.join(folder, f"{self.slug}_{name}.png")
            bpy.ops.render.render(write_still=True)
            print("preview", scene.render.filepath)
        del wheels


# Where the pictures are taken from: target, distance, degrees from straight ahead (positive = from the car's right),
# height angle, focal length.
VIEWS = {
    "front": ((0, 0.1, 1.0), 13, -36, 18, 70),
    "rear": ((0, -0.1, 1.0), 13, 145, 22, 70),
    "side": ((0, 0, 1.05), 14, 90, 4, 78),
    "top": ((0, 0, 1.0), 14, 180, 88, 75),
    "nose": ((0, 0, 1.0), 13, 0, 8, 95),
    "tail": ((0, 0, 1.0), 13, 180, 10, 95),
    "low": ((0, 0.2, 0.9), 11, 28, 3, 60),
    "under": ((0, 0, 0.7), 13, 200, -50, 75),
    "closeunder": ((0, 0, 0.55), 6.5, 184, -62, 60),
    "closefront": ((0.15, 1.4, 1.0), 6.5, 32, 20, 75),
    "closerear": ((0, -1.4, 1.1), 6.5, 158, 24, 75),
    "closecabin": ((0, 0.0, 1.35), 6.5, 62, 34, 75),
    "closewheel": ((0.9, 1.5, 0.8), 5.5, 62, 12, 70),
    "closeside": ((0.5, 0, 1.1), 6.5, 98, 16, 70),
    "chase": ((0, 0, 1.2), 12, 180, 28, 55),
}


def _tree(obj):
    mesh = obj.data
    points = [obj.matrix_world @ v.co for v in mesh.vertices]
    return BVHTree.FromPolygons(points, [tuple(p.vertices) for p in mesh.polygons])


def _see_through(slot, share=0.6):
    """The game lets this share of the light through tinted windows, so the pictures do it too."""
    material = bpy.data.materials.get(slot)
    if material:
        node = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        node.inputs["Alpha"].default_value = 1 - share


def _use_gpu(scene, samples):
    """Cycles on the one card that is free for it, denoised."""
    tk.use_one_card(scene)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
