# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Brickhouse: the poster car. A long-hood, short-deck fastback muscle coupe, cast in metal.

    tools/game model vehicles/brickhouse [--sheet front34,rear34,side,front] [--chrome]
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import brickhouse_engine as engine
import brickhouse_face as face
import brickhouse_inside as inside
import brickhouse_panels as panels
import brickhouse_under as under
import muscle_mesh as mm
import muscle_parts as mp
import muscle_studio as studio
import toylib as tk
from brickhouse_shape import ARCH_FRONT, ARCH_REAR, C, cabin_top, form, hood, side, top
from muscle_kit import Group

SLUG = "brickhouse"


def main():
    tk.start()
    t = time.time()
    shell, door_left, door_right = panels.castings()
    print(f"cut {time.time() - t:.1f} s")

    car = mm.Node("Body")
    car.skins.append((shell, form))
    trims = panels.arch_lips(form) + panels.window_trim(form) + [face.grille_trim(form), face.tail_trim(form)]
    for obj in trims:
        car.take(obj)
    parts = car.parts
    panels.glass(parts)
    panels.louvres(parts)
    panels.cowl(parts)
    panels.under_spoiler(parts)
    face.front(parts)
    face.rear(parts)
    face.bumper_stubs(parts)
    face.badges(parts, form)
    ring = C["primary_mount"]
    parts.extend(mp.weapon_ring(ring, 0.5 * C["mount_scale"], cabin_top))
    # The studs stand in front of the ducktail, which can be lost; the rails reach out above it.
    parts.extend(mp.rack_rails(C["rack_mount"], C["mount_scale"], top, -2.34, -3.40, (-2.46, -2.86)))
    for arch, inner in ((ARCH_FRONT, under.WELL_FRONT), (ARCH_REAR, under.WELL_REAR)):
        well = mp.wheel_well(arch, side, inner=inner)
        parts.extend(well)
        parts.extend(well.mirrored())
    for build in (under.base_plate, under.relief, under.exhaust, under.bulkheads, under.leaf_springs):
        build(parts)
    inside.build(parts)
    engine.build(parts)
    car.skins.append((engine.scoop(), engine.scoop_form))

    nodes = [car]
    for name, build, at in (
        ("Part_FrontBumper", face.front_bumper, (0, 3.5, 0.68)),
        ("Part_RearBumper", face.rear_bumper, (0, -3.5, 0.72)),
        ("Part_Topside", panels.spoiler, (0, -3.28, 1.5)),
    ):
        node = mm.Node(name, at)
        build(node.parts)
        nodes.append(node)
    lid = mm.Node("Part_Hood", (0, 2.22, 1.42))
    lid.skins.append((panels.hood_part(lid.parts), hood))
    nodes.append(lid)
    for name, obj, s in (("Part_SideLeft", door_left, -1), ("Part_SideRight", door_right, 1)):
        node = mm.Node(name, (s * 1.36, 0.02, 0.98))
        node.skins.append((obj, form))
        panels.door_parts(node.parts, s)
        nodes.append(node)
    fan = mm.Node("Spin_Z_Fan", (0, 2.755, 0.95))
    blades = Group()
    engine.fan(blades)
    fan.parts.extend(blades.moved(0, 2.755, 0.95))
    nodes.append(fan)
    nodes += under.moving_parts()
    for node in nodes:
        node.finish()
    print(f"built {time.time() - t:.1f} s")
    tk.export(f"vehicles/{SLUG}")
    studio.from_command_line(SLUG, C)
    if tk.wants_preview():
        tk.preview(f"vehicles/{SLUG}", views=("front", "rear", "side", "top"))


if __name__ == "__main__":
    main()
