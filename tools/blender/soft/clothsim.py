# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Cloth simulation in the background: numpy in, numpy out.

Blender's solver is made for metres, our models are in centimetres, so everything is scaled on the way in
and back on the way out. The solver starts from `start` positions and tries to reach the lengths of
`rest`: a start shape that is squeezed together makes folds, exactly like pushing a tablecloth.
"""

import bpy
import numpy as np

import softlib as sl

tk = sl.tk


class ClothSim:
    """One scene with colliders and one or more cloths. `scale` is Blender units per centimetre."""

    def __init__(self, scale=0.02, gravity=9.81, name="Sim"):
        self.scale = scale
        self.scene = bpy.context.scene
        self.scene.gravity = (0.0, 0.0, -gravity)
        self.scene.frame_set(1)
        self.objects = []
        self.cloths = []
        self.name = name
        self.frame = 1

    def _object(self, name, verts, faces, edges=()):
        mesh = bpy.data.meshes.new(f"{self.name}_{name}")
        faces = [tuple(int(i) for i in f) for f in faces]
        mesh.from_pydata((np.asarray(verts, float) * self.scale).tolist(), [tuple(e) for e in edges], faces)
        mesh.update()
        obj = bpy.data.objects.new(mesh.name, mesh)
        self.scene.collection.objects.link(obj)
        self.objects.append(obj)
        return obj

    def collider(self, name, verts, faces, gap=0.1, friction=20.0, single_sided=False):
        """Something the cloth lies on. `gap` is the distance the cloth keeps, in cm."""
        obj = self._object(name, verts, faces)
        obj.modifiers.new("Collision", "COLLISION")
        c = obj.collision
        c.thickness_outer = max(0.001, gap * self.scale)
        c.thickness_inner = max(0.001, 4.0 * gap * self.scale)
        c.cloth_friction = friction
        c.damping = 0.1
        c.use_culling = single_sided
        return obj

    def box(self, name, lo, hi, gap=0.1, friction=20.0):
        lo, hi = np.asarray(lo, float), np.asarray(hi, float)
        pick = np.array([[x, y, z] for x in (0, 1) for y in (0, 1) for z in (0, 1)], float)
        verts = lo + pick * (hi - lo)
        faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
        return self.collider(name, verts, faces, gap, friction)

    def floor(self, z=0.0, reach=400.0, gap=0.1, friction=20.0):
        verts = [(-reach, -reach, z), (reach, -reach, z), (reach, reach, z), (-reach, reach, z)]
        return self.collider("Floor", verts, [(0, 1, 2, 3)], gap, friction)

    def cloth(self, name, start, faces, rest=None, edges=(), pins=None, thickness=0.2, self_collision=True, quality=8,
              collision_quality=3, mass=0.3, tension=15.0, compression=15.0, shear=5.0, bending=0.5, damping=5.0,
              bending_damping=0.5, air=1.0, friction=5.0, pressure=None, shrink=0.0, sewing=None, speed=1.0,
              self_friction=5.0, self_thickness=None):
        """`thickness` is the whole thickness of the cloth in cm (distance between two layers). `pins` is an
        array with 1 for vertices that stay where they are."""
        obj = self._object(name, start, faces, edges)
        if rest is not None:
            obj.shape_key_add(name="Start")
            key = obj.shape_key_add(name="Rest")
            key.data.foreach_set("co", (np.asarray(rest, np.float32) * self.scale).ravel())
            key.value = 0.0
        mod = obj.modifiers.new("Cloth", "CLOTH")
        s, c = mod.settings, mod.collision_settings
        if rest is not None:
            s.rest_shape_key = obj.data.shape_keys.key_blocks["Rest"]
        s.quality = quality
        s.time_scale = speed
        s.mass = mass
        s.air_damping = air
        s.tension_stiffness = s.tension_stiffness_max = tension
        s.compression_stiffness = s.compression_stiffness_max = compression
        s.shear_stiffness = s.shear_stiffness_max = shear
        s.bending_stiffness = s.bending_stiffness_max = bending
        s.tension_damping = s.compression_damping = s.shear_damping = damping
        s.bending_damping = bending_damping
        s.shrink_min = shrink
        if pressure is not None:
            s.use_pressure = True
            s.uniform_pressure_force = pressure
        if sewing is not None:
            s.use_sewing_springs = True
            s.sewing_force_max = sewing
        if pins is not None:
            group = obj.vertex_groups.new(name="Pin")
            weights = np.asarray(pins, float)
            for w in np.unique(weights[weights > 0]):
                group.add(np.nonzero(weights == w)[0].tolist(), float(w), "REPLACE")
            s.vertex_group_mass = "Pin"
        c.use_collision = True
        c.collision_quality = collision_quality
        c.distance_min = max(0.001, 0.5 * thickness * self.scale)
        c.friction = friction
        c.use_self_collision = self_collision
        # Must stay below the length of an edge, or neighbours push each other away.
        c.self_distance_min = max(0.001, (self_thickness or thickness) * self.scale)
        c.self_friction = self_friction
        mod.point_cache.frame_start = 1
        mod.point_cache.frame_end = 1000
        self.cloths.append(obj)
        return obj

    def run(self, frames, watch=None):
        """Steps the solver. `watch(frame, positions of the first cloth)` may print or move things."""
        self.scene.frame_end = max(self.scene.frame_end, self.frame + frames)
        for _ in range(frames):
            self.frame += 1
            self.scene.frame_set(self.frame)
            if watch and self.frame % 10 == 0:
                watch(self.frame, self.positions(self.cloths[0]))

    def positions(self, obj):
        """Where the vertices of a cloth are now, in cm."""
        graph = bpy.context.evaluated_depsgraph_get()
        mesh = obj.evaluated_get(graph).data
        out = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
        mesh.vertices.foreach_get("co", out)
        return out.reshape(-1, 3).astype(np.float64) / self.scale

    def close(self):
        for obj in self.objects:
            bpy.data.objects.remove(obj)
        self.objects, self.cloths = [], []


def settle_report(before, after):
    """How far the cloth still moves: the largest and the mean step."""
    step = np.linalg.norm(after - before, axis=1)
    return f"moves {step.max():.3f} max, {step.mean():.4f} mean per frame"
