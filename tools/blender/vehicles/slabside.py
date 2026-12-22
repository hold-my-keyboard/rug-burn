# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""SLABSIDE: a cab-over box truck gone to war. Big Rig class.

Build and look at it:  tools/game model vehicles/slabside --preview
Numbers come from the shell table (tools/blender/contract.json); proportions are in sb_layout.py.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bigrig_chassis as C  # noqa: E402
import bigrig_gear as G  # noqa: E402
import bigrig_skin as S  # noqa: E402
import lh_engine  # noqa: E402
import toylib as tk  # noqa: E402
import sb_box  # noqa: E402
import sb_cab  # noqa: E402
import sb_face  # noqa: E402
import sb_gear  # noqa: E402
import sb_layout as L  # noqa: E402
from bigrig_kit import Bag  # noqa: E402
from mathutils import Matrix  # noqa: E402

MIRROR = Matrix.Scale(-1, 4, (1, 0, 0))


def main():
    tk.start()
    cab, cab_skin = sb_cab.shell()
    box, box_skin = sb_box.shell()
    collar = Bag()
    G.gun_collar(collar, L.PRIMARY, "BodyPaint", 1.32, 0.74, L.FLOOR_Z)
    pieces = {
        "cab": cab,
        "windows": sb_cab.windows(cab_skin),
        "shutters": sb_cab.shutters(cab_skin),
        "cab trims": sb_cab.trims(cab_skin),
        "interior": sb_cab.interior(),
        "gun collar": collar,
        "engine bay": sb_face.engine_bay(),
        "headlamps": sb_face.headlamps(cab_skin),
        "mirrors": sb_face.mirrors(cab_skin),
        "bumper mounts": sb_face.bumper_mounts(),
        "box": box,
        "box walls": sb_box.walls(box_skin),
        "wall tools": sb_box.tools_on_walls(box_skin),
        "front wall": sb_box.front_wall(box_skin),
        "roof": sb_box.roof(),
        "rear": sb_box.rear(box_skin),
        "rails": sb_gear.rails(),
        "gap": sb_gear.gap(),
        "side mounts": sb_gear.side_mounts(),
        "tail": sb_gear.tail(),
    }
    S.report(pieces)
    body = Bag()
    for piece in pieces.values():
        body.extend(piece)
    panel, panel_skins = sb_face.panel_part(cab_skin)
    S.finish(panel, "Part_Hood", skins=panel_skins)
    S.finish(sb_face.bumper(), "Part_FrontBumper")
    roof, roof_skins = sb_cab.roof_part()
    S.finish(roof, "Part_Topside", skins=roof_skins)
    S.finish(sb_gear.rear_bumper(), "Part_RearBumper")
    side = sb_gear.side_part()
    S.finish(side, "Part_SideRight")
    S.finish(Bag().extend(side, MIRROR), "Part_SideLeft")
    S.finish(body, "Body", at=(0, 0, 0), skins=[cab_skin, box_skin])
    # what moves
    C.running_gear(L.FRONT_Y, L.REAR_Y, L.WHEEL_R, L.RAIL_X, L.RAIL_Z0, 0.98)
    S.finish(C.stack(sb_gear.STACK, L.EXHAUSTS[0].z, "BrushedSteel"), "Exhaust_R", at=sb_gear.STACK, least=(0, 700, 420, 240))
    S.finish(lh_engine.fan(sb_face.FAN, 0.9), "Spin_Z_Fan", at=sb_face.FAN)
    S.finish(Bag().extend(G.whip(0.9, "ColorPlastic#c4241c"), Matrix.Translation(sb_box.WHIP)), "Antenna_0", at=sb_box.WHIP, least=(0, 100, 60, 40))
    for i, at in enumerate(sb_box.BEACONS):
        S.finish(Bag().extend(sb_box.beacon(), Matrix.Translation(at)), f"Beacon_{i}", at=at)
    print(f"  total {S.triangles()} triangles")
    tk.export("vehicles/slabside")
    if tk.wants_preview():
        S.preview_wheels(L.WHEELS)
        tk.preview("vehicles/slabside", views=("front", "side", "rear", "top"))


main()
