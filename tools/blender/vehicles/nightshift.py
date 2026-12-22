# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Nightshift: a wide-body street tuner coupe of the nineties, low, bolted together and ready for the night.

    tools/game model vehicles/nightshift [--sheet front34,rear34,side,front] [--chrome]
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import muscle_mesh as mm
import muscle_parts as mp
import muscle_studio as studio
import nightshift_engine as engine
import nightshift_face as face
import nightshift_inside as inside
import nightshift_panels as panels
import nightshift_trim as trim
import nightshift_under as under
import toylib as tk
from muscle_kit import Group
from nightshift_shape import ARCH_FRONT, ARCH_REAR, C, body, cabin_top, form, side, top

SLUG = "nightshift"


def main():
    tk.start()
    t = time.time()
    shell, door_left, door_right, front, rear = panels.castings()
    print(f"cut {time.time() - t:.1f} s")
    car = mm.Node("Body")
    car.skins.append((shell, form))
    on_shell, on_front, on_rear, rivets = panels.flares()
    for obj in on_shell + trim.rubber(form):
        car.take(obj)
    parts = car.parts
    parts.extend(mp.weapon_ring(C["primary_mount"], 0.5 * C["mount_scale"], cabin_top))
    # They end where the necks of the wing begin.
    parts.extend(mp.rack_rails(C["rack_mount"], C["mount_scale"], top, -1.84, -2.78, (-2.02, -2.60)))
    for arch, inner in ((ARCH_FRONT, under.WELL_FRONT), (ARCH_REAR, under.WELL_REAR)):
        well = mp.wheel_well(arch, side, inner=inner, bottom=0.43)
        parts.extend(well)
        parts.extend(well.mirrored())
    trim.rivets(parts, rivets)
    for build in (
        trim.glass, trim.under_wing, trim.skirts, face.lamps, face.emblem, face.behind_front, face.rear, face.behind_rear,
        face.exhaust_tip, under.base_plate, under.relief, under.number, under.exhaust, under.glow, under.bulkheads,
        inside.build, engine.build,
    ):
        build(parts)

    nodes = [car]
    for name, obj, extra, build, at in (
        ("Part_FrontBumper", front, on_front, face.front_cover, (0, 3.2, 0.62)),
        ("Part_RearBumper", rear, on_rear, face.rear_cover, (0, -3.1, 0.64)),
        ("Part_SideLeft", door_left, [], lambda out: trim.door_parts(out, -1), (-1.3, 0.15, 0.95)),
        ("Part_SideRight", door_right, [], lambda out: trim.door_parts(out, 1), (1.3, 0.15, 0.95)),
    ):
        node = mm.Node(name, at)
        node.skins.append((obj, form))
        for o in extra:
            node.take(o)
        build(node.parts)
        nodes.append(node)
    hood = mm.Node("Part_Hood", (0, 2.27, 1.22))
    hood.skins.append((trim.hood_part(hood.parts), body))
    wing = mm.Node("Part_Topside", (0, -3.1, 1.7))
    trim.wing(wing.parts)
    nodes += [hood, wing]
    for x, name in ((-0.31, "L"), (0.31, "R")):
        at = (x, 2.735, 0.77)
        fan = mm.Node(f"Spin_Z_Fan{name}", at)
        blades = Group()
        engine.fan(blades)
        fan.parts.extend(blades.moved(*at))
        nodes.append(fan)
    nodes += under.moving_parts()
    for node in nodes:
        node.finish()
    print(f"built {time.time() - t:.1f} s")
    tk.export(f"vehicles/{SLUG}")
    studio.from_command_line(SLUG, C)


if __name__ == "__main__":
    main()
