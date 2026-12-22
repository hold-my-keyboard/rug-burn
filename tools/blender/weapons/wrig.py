# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""From parts to a model file: pivots and sockets, levels of detail, checks, export.

Every primary has the same skeleton (`primary()`): Base > Yaw > Pitch > Recoil > Muzzle_0, with the
elevation axis and the muzzle where the simulation expects them. Parts hang on these empties:

    rig = wrig.primary()
    wrig.node("Barrel", make_barrel, rig.recoil)     # make_barrel(m) fills a wlib.Mesh, once per level
    wrig.report("he_cannon", limits=(1.7, 1.5, 3.0), recoil=0.2)
    wrig.export("he_cannon")

A projectile begins with `wrig.start()` instead and hangs its parts on nothing or on one `empty`.
"""

import math
import sys
from collections import namedtuple

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

import toylib as tk
import wlib

# The elevation axis of every primary, and how far in front of it shots come out. The simulation
# computes muzzles from the same two numbers (`core_sim::combat::muzzle`); a test in
# `asset_gen::weapons` compares them.
PIVOT = Vector((0.0, 0.0, 0.45))
REACH = 1.6
# What a tank turret leaves free up to this height, with a little air: half the width, the wall
# behind, and the radius of the two corners at the back.
SLOT_HALF, SLOT_HEIGHT, SLOT_BACK, SLOT_CORNER = 0.54, 0.76, -0.79, 0.28
# The steepest and the lowest elevation of any shell, degrees.
STEEP, LOW = 45.0, -18.0
SHARP = 38.0
# Within this distance of the elevation axis things go through each other on purpose.
SHAFT = 0.13
# The round in the breech shows up again at this share of the recoil (`RELOAD_FROM` in weapons.rs).
LOADED_FROM = 0.45

_frames = {}
Rig = namedtuple("Rig", "base yaw pitch recoil")


def empty(name, at, parent=None, axis=None):
    """A pivot or socket at a weapon-space position. With `axis` its own Z axis points there."""
    obj = bpy.data.objects.new(name, None)
    obj.empty_display_size = 0.1
    bpy.context.scene.collection.objects.link(obj)
    frame = Matrix.Translation(Vector(at))
    if axis is not None:
        frame = frame @ wlib.turn_to(axis)
    obj.parent = parent
    obj.matrix_local = _frames[parent].inverted() @ frame if parent else frame
    _frames[obj] = frame
    return obj


def start():
    """An empty scene."""
    tk.start()
    _frames.clear()


def primary():
    """An empty scene with the skeleton of a main weapon."""
    start()
    base = empty("Base", (0, 0, 0))
    yaw = empty("Yaw", (0, 0, 0), base)
    pitch = empty("Pitch", PIVOT, yaw)
    recoil = empty("Recoil", PIVOT, pitch)
    empty("Muzzle_0", PIVOT + Vector((0, REACH, 0)), recoil)
    return Rig(base, yaw, pitch, recoil)


def _object(name, m, parent):
    """Turns a `wlib.Mesh` into an object whose origin is the pivot it hangs on."""
    frame = _frames[parent] if parent else Matrix.Identity(4)
    inside = frame.inverted()
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(inside @ p) for p in m.points], [], m.faces)
    layer = mesh.uv_layers.new(name="UVMap")
    layer.data.foreach_set("uv", [n for corners in m.uvs for uv in corners for n in uv])
    mesh.polygons.foreach_set("material_index", m.face_slots)
    mesh.polygons.foreach_set("use_smooth", [True] * len(m.faces))
    for slot in m.slots:
        kind, _, color = slot.partition("#")
        mesh.materials.append(tk.material(kind, "#" + color if color else None))
    # Edges are crisp by angle, except around turned and swept shapes, which stay round however few
    # corners they have.
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.faces.ensure_lookup_table()
    limit = math.radians(SHARP)
    for edge in bm.edges:
        if len(edge.link_faces) != 2:
            raise ValueError(f"{name}: a shape is not closed near {frame @ edge.verts[0].co}")
        a, b = (m.bands[f.index] for f in edge.link_faces)
        edge.smooth = (a == b and a >= 0) or edge.calc_face_angle(0) < limit
    bm.to_mesh(mesh)
    bm.free()
    obj = tk.add_object(name, mesh, parent)
    mod = obj.modifiers.new("Weighted", "WEIGHTED_NORMAL")
    mod.keep_sharp = True
    return obj


def node(name, make, parent=None, levels=wlib.LEVELS):
    """Builds a part at every level of detail: `make(m)` is called with a `wlib.Mesh` for each."""
    out = []
    for level in range(levels):
        m = wlib.Mesh(level)
        make(m)
        if m.faces:
            out.append(_object(f"{name}_LOD{level}", m, parent))
    return out


# ---------------------------------------------------------------------------------------------
# Checks


def _under(obj, root):
    while obj:
        if obj.name == root:
            return True
        obj = obj.parent
    return False


def meshes(level=0):
    return [o for o in bpy.context.scene.objects if o.type == "MESH" and o.name.endswith(f"_LOD{level}")]


def _points(objects):
    bpy.context.view_layer.update()
    return [o.matrix_world @ v.co for o in objects for v in o.data.vertices]


def _triangles(objects):
    return sum(len(p.vertices) - 2 for o in objects for p in o.data.polygons)


def _outside_slot(p):
    """How far a point is outside the slot of a tank turret, seen from above."""
    x, y = abs(p.x), p.y
    middle = SLOT_HALF - SLOT_CORNER
    if x > middle and y < SLOT_BACK + SLOT_CORNER:
        return math.hypot(x - middle, y - SLOT_BACK - SLOT_CORNER) - SLOT_CORNER
    return max(x - SLOT_HALF, SLOT_BACK - y)


def _clashes(recoil):
    """Where the tilting part of the gun runs into its own fixed part:
    {(moving, fixed): (faces cut, degrees, place)}. The shaft and what goes through it are left out."""
    bpy.context.view_layer.update()
    trees = [(o.name[:-5], BVHTree.FromPolygons([o.matrix_world @ v.co for v in o.data.vertices],
                                                [tuple(f.vertices) for f in o.data.polygons]))
             for o in meshes() if not _under(o, "Pitch")]
    found = {}
    for obj in meshes():
        if not _under(obj, "Pitch"):
            continue
        points = [obj.matrix_world @ v.co - PIVOT for v in obj.data.vertices]
        off = [math.hypot(p.y, p.z) for p in points]
        faces = [tuple(f.vertices) for f in obj.data.polygons if min(off[v] for v in f.vertices) > SHAFT]
        # The round in the breech is not there while the gun is far back.
        travel = recoil * (LOADED_FROM if obj.name.startswith("Loaded") else 1.0) if _under(obj, "Recoil") else 0.0
        for degrees in (LOW, -9.0, 0.0, 15.0, 30.0, STEEP):
            tilt = Matrix.Rotation(math.radians(degrees), 3, "X")
            for back in {0.0, travel}:
                moved = [PIVOT + tilt @ (p - Vector((0, back, 0))) for p in points]
                tree = BVHTree.FromPolygons(moved, faces)
                for name, other in trees:
                    pairs = tree.overlap(other)
                    key = (obj.name[:-5], name)
                    if len(pairs) > found.get(key, (0,))[0]:
                        found[key] = (len(pairs), degrees, moved[faces[pairs[0][0]][0]])
    return found


def report(slug, limits=None, recoil=0.0):
    """Prints triangles and measurements, and a warning for every rule the model breaks."""
    counts = [_triangles(meshes(level)) for level in range(wlib.LEVELS)]
    for obj in meshes():
        print(f"  {obj.name[:-5]:<24} {_triangles([obj]):>6} triangles")
    points = _points(meshes())
    lo = Vector([min(p[i] for p in points) for i in range(3)])
    hi = Vector([max(p[i] for p in points) for i in range(3)])
    print(f"{slug}: triangles {counts}  x {lo.x:.2f}..{hi.x:.2f}  y {lo.y:.2f}..{hi.y:.2f}  z {lo.z:.2f}..{hi.z:.2f}")
    if not limits:
        return
    width, height, length = limits
    if hi.x - lo.x > width or hi.z > height or hi.y - lo.y > length or lo.z < -0.05:
        print(f"WARNING {slug}: leaves the box {width} wide, {height} high, {length} long")
    worst = max((p for p in points if p.z < SLOT_HEIGHT), key=_outside_slot)
    if _outside_slot(worst) > 0:
        print(f"WARNING {slug}: sticks {_outside_slot(worst):.3f} into the cheeks of a tank turret at "
              f"x {worst.x:.2f} y {worst.y:.2f} z {worst.z:.2f}")
    # The tail of the gun swings down when it aims up. Inside the ring there is a pit down to the
    # roof, behind it there is the roof itself.
    turning = _points([o for o in meshes() if _under(o, "Pitch")])
    moving = _points([o for o in meshes() if _under(o, "Recoil")])
    for degrees in (LOW, STEEP):
        tilt = Matrix.Rotation(math.radians(degrees), 3, "X")
        back = Vector((0, -recoil, 0))
        tail = [PIVOT + tilt @ (p - PIVOT) for p in turning] + [PIVOT + tilt @ (p + back - PIVOT) for p in moving]
        tail = [p for p in tail if p.y < 0.5]
        lowest = min(tail, key=lambda p: p.z)
        note = "WARNING: into the roof" if lowest.z < -0.01 else "ok"
        print(f"  at {degrees:+.0f} degrees the tail is down to {lowest.z:.2f} at y {lowest.y:.2f} ({note})")
    for (moving, fixed), (cut, degrees, p) in sorted(_clashes(recoil).items()):
        print(f"WARNING {slug}: {moving} runs into {fixed}, worst at {degrees:+.0f} degrees with {cut} faces, "
              f"near x {p.x:.2f} y {p.y:.2f} z {p.z:.2f}")


def export(slug):
    """Writes assets/models/weapons/<slug>.glb."""
    return tk.export("weapons/" + slug)


def argument(name, default=None):
    """Value of `--name value` on the command line."""
    argv = sys.argv
    return argv[argv.index(name) + 1] if name in argv and argv.index(name) + 1 < len(argv) else default
