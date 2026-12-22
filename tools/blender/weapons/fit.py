# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Puts the weapons on the real vehicle models: pictures, and a check that nothing collides.

    tools/game model weapons/fit                       checks every gun on every shell, no pictures
    tools/game model weapons/fit --items               the same for everything on the rack, rear and front mounts
    tools/game model weapons/fit --shells dustmite,bulwark --guns he_cannon --preview --views rear,player

"player" is what an opponent sees from behind at 15 units, in the pixels of a 1080p screen.

The check turns the gun all the way round at several elevations between the limits of the shell and
lists what it cuts into, up to which elevation, in which directions (degrees to the left of straight
ahead) and where on the car. The game does not stop a turret there, so a hit is a fault of one of the
two models. The ring stands on the roof and touches it by design; it is left out.

`--items` lists what each item cuts into where it stands, the missile rack also while it tilts up and opens its
lids. Bolted plates may sink into the bumper or shelf that carries them, everything else is a fault.
"""

import json
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import toylib as tk  # noqa: E402
import wrig  # noqa: E402
import wview  # noqa: E402

GUNS = ("nail_gatling", "he_cannon", "rail_zapper", "torch", "saw_launcher")
ITEMS = {
    "homing_missiles": "rack_mount", "cap_mines": "rear_mount", "glue_dispenser": "rear_mount",
    "oil_dispenser": "rear_mount", "emp_shock": "front_mount",
}
# How far the missile rack is open, 1 = ready to fire. The lids swing widest on the way.
OPENING = (0.0, 0.25, 0.5, 1.0)
# Items are tried this much higher, so that feet standing on a shelf do not count as a collision.
HAIR = 0.004
# Steps of the turn, degrees. The narrowest thing on a roof (an exhaust) is about 8 degrees wide.
TURN = 15
# Elevations to try, as shares of the lowest and the highest one the shell allows.
DOWN, UP = (1.0, 0.75, 0.5, 0.25, 0.0), (0.5, 1.0)
# Nothing of a gun is farther from its axis than this, in units of the gun.
REACH = 1.75
# Everything of the gun below this height over the mounting face belongs to the ring.
RING = 0.1
# 1280 x 860 pixels cut out of a picture 1080 high with a vertical field of view of 55 degrees.
PLAYER_LENS, PLAYER_AWAY, PLAYER_DOWN = 29.2, 15.0, math.radians(20)


def load(path):
    """Imports a glb and returns its new objects. Blender turns it back to Z up, Y forward."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    return [o for o in bpy.data.objects if o not in before]


def shell_slugs():
    with open(os.path.join(tk.HERE, "contract.json")) as f:
        return [row["slug"] for row in json.load(f)]


def vehicle(slug):
    path = os.path.join(tk.MODELS, "vehicles", slug + ".glb")
    return load(path) if os.path.exists(path) else []


def mount(weapon, shell, place="primary_mount"):
    """Loads a weapon and stands it on one of the shell's mounts at the size the game uses."""
    parts = load(os.path.join(tk.MODELS, "weapons", weapon + ".glb"))
    frame = Matrix.Translation(shell[place]) @ Matrix.Scale(shell["mount_scale"], 4)
    for obj in parts:
        if obj.parent is None:
            obj.matrix_world = frame @ obj.matrix_world
    bpy.context.view_layer.update()
    return parts


def _finest(objects):
    return [o for o in objects if o.type == "MESH" and o.data.polygons and ("_LOD" not in o.name or "_LOD0" in o.name)]


def _triangles(objects, inside, keep=lambda p: True):
    """Points and faces in the frame `inside`; only faces with a corner that passes `keep`."""
    points, faces = [], []
    for obj in objects:
        matrix = inside @ obj.matrix_world
        start = len(points)
        moved = [matrix @ v.co for v in obj.data.vertices]
        good = [keep(p) for p in moved]
        points += moved
        faces += [[start + v for v in p.vertices] for p in obj.data.polygons if any(good[v] for v in p.vertices)]
    return points, faces


def _under(obj, name):
    while obj:
        if obj.name.split(".")[0].split("_LOD")[0] == name:
            return True
        obj = obj.parent
    return False


def _near(p):
    return p.x * p.x + p.y * p.y < REACH * REACH and p.z > -REACH


def collisions(gun, body, shell):
    """{part of the car: [(elevation, turned, faces cut, place on the car)]}, all in degrees and game units."""
    frame = Matrix.Translation(shell["primary_mount"]) @ Matrix.Scale(shell["mount_scale"], 4)
    home = frame.inverted()
    parts = _finest(gun)
    lifted = [o for o in parts if _under(o, "Pitch")]
    turning = [o for o in parts if _under(o, "Yaw") and not _under(o, "Pitch")]
    still, still_faces = _triangles(turning, home, lambda p: p.z > RING)
    tilted, tilted_faces = _triangles(lifted, home)
    faces = still_faces + [[len(still) + v for v in f] for f in tilted_faces]
    _, low, high = shell["turret_limits"]
    guns = []
    for pitch in [-low * share for share in DOWN] + [high * share for share in UP]:
        tilt = Matrix.Translation(wrig.PIVOT) @ Matrix.Rotation(math.radians(pitch), 4, "X") @ Matrix.Translation(-wrig.PIVOT)
        guns.append((pitch, BVHTree.FromPolygons(still + [tilt @ p for p in tilted], faces)))
    hits = {}
    for obj in _finest(body):
        points, near = _triangles([obj], home, _near)
        if not near:
            continue
        # A tank's turret turns together with the gun, so only the elevation matters there.
        for yaw in (0,) if _under(obj, "Turret") else range(0, 360, TURN):
            back = Matrix.Rotation(math.radians(-yaw), 3, "Z")
            other = BVHTree.FromPolygons([back @ p for p in points], near)
            for pitch, tree in guns:
                cut = {face for _, face in tree.overlap(other)}
                if cut:
                    middle = sum((points[near[face][0]] for face in cut), Vector()) / len(cut)
                    hits.setdefault(obj.name.split(".")[0], []).append((pitch, yaw, len(cut), frame @ middle))
    return hits


def moving(parts):
    """(node, its pose, the pose of its twin called `<name>_Open`) for everything that moves when the rack opens."""
    named = {o.name.split(".")[0]: o for o in parts}
    pairs = [(o, named.get(name.split("_LOD")[0] + "_Open")) for name, o in named.items()]
    return [(o, o.matrix_basis.copy(), twin.matrix_basis.copy()) for o, twin in pairs if twin]


def contacts(item, body, stages):
    """{part of the car: (faces cut, place on the car, how far open)}, the worst of all stages of opening."""
    still = []
    for obj in _finest(body):
        points, faces = _triangles([obj], Matrix())
        still.append((obj.name.split(".")[0].split("_LOD")[0], points, faces, BVHTree.FromPolygons(points, faces)))
    worst = {}
    nodes = moving(item)
    for share in stages:
        for obj, shut, wide in nodes:
            obj.location = shut.translation.lerp(wide.translation, share)
            obj.rotation_quaternion = shut.to_quaternion().slerp(wide.to_quaternion(), share)
        bpy.context.view_layer.update()
        tree = BVHTree.FromPolygons(*_triangles(_finest(item), Matrix.Translation((0, 0, HAIR))))
        for name, points, faces, other in still:
            cut = {face for _, face in tree.overlap(other)}
            if len(cut) > worst.get(name, (0,))[0]:
                middle = sum((points[faces[face][0]] for face in cut), Vector()) / len(cut)
                worst[name] = (len(cut), middle, share)
    return worst


def check_items(slug, shell):
    for item, place in ITEMS.items():
        wrig.start()
        body = vehicle(slug)
        if not body:
            print(f"{slug}: no model yet")
            return
        rack = item == "homing_missiles"
        hits = contacts(mount(item, shell, place), body, OPENING if rack else (0.0,))
        text = "; ".join(
            f"{name}, {count} faces near ({at.x:.2f} {at.y:.2f} {at.z:.2f})" + (f", {share:.0%} open" if rack else "")
            for name, (count, at, share) in sorted(hits.items())
        )
        print(f"FIT {slug:<11} {item:<15} {'cuts into ' + text if hits else 'free'}", flush=True)


def _arcs(turned):
    """Directions as text: [0, 15, 180, 345] becomes "345..15, 180"."""
    turned = sorted(set(turned))
    if len(turned) == 360 // TURN:
        return "all round"
    starts = [t for t in turned if (t - TURN) % 360 not in turned]
    text = []
    for start in starts:
        end = start
        while (end + TURN) % 360 in turned:
            end = (end + TURN) % 360
        text.append(f"{start}..{end}" if end != start else f"{start}")
    return ", ".join(text)


def describe(name, hits, high):
    top = max(pitch for pitch, *_ in hits)
    worst = max(hits, key=lambda h: h[2])
    limit = "at every elevation" if top >= high else f"up to {top:+.0f} degrees"
    at = " ".join(f"{v:.2f}" for v in worst[3])
    return f"{name} {limit}, turned {_arcs([h[1] for h in hits])}, worst {worst[2]} faces near ({at})"


def main():
    chosen = (wrig.argument("--shells") or ",".join(shell_slugs())).split(",")
    guns = (wrig.argument("--guns") or ",".join(GUNS)).split(",")
    pitch, yaw = float(wrig.argument("--pitch", 0)), float(wrig.argument("--yaw", 0))
    for slug in chosen:
        shell = tk.contract(slug)
        if "--items" in sys.argv:
            check_items(slug, shell)
            continue
        for gun in guns:
            wrig.start()
            body = vehicle(slug)
            if not body:
                print(f"{slug}: no model yet")
                break
            parts = mount(gun, shell)
            if tk.wants_preview():
                for obj in parts:
                    name = obj.name.split(".")[0]
                    if name in ("Pitch", "Yaw"):
                        obj.rotation_mode = "XYZ"
                        obj.rotation_euler["XYZ".index("X" if name == "Pitch" else "Z")] += math.radians(pitch if name == "Pitch" else yaw)
                mount_at = shell["primary_mount"]
                eye = mount_at + Vector((4.0, -math.cos(PLAYER_DOWN) * PLAYER_AWAY, math.sin(PLAYER_DOWN) * PLAYER_AWAY))
                player = ("player", eye, mount_at, PLAYER_LENS)
                views = [player if v == "player" else v for v in (wrig.argument("--views") or "player").split(",")]
                wview.render(f"fit_{slug}_{gun}", views, int(wrig.argument("--level", 0)), tag=wrig.argument("--tag") or "")
                continue
            hits = collisions(parts, body, shell)
            text = "; ".join(describe(name, hits[name], shell["turret_limits"][2]) for name in sorted(hits))
            print(f"FIT {slug:<11} {gun:<13} {'cuts into ' + text if hits else 'free all the way round'}", flush=True)


if __name__ == "__main__":
    main()
