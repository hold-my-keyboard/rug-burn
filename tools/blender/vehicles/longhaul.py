# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""LONGHAUL: a long-nose highway tractor with a sleeper cab. Big Rig class.

Build and look at it:  tools/game model vehicles/longhaul --preview
Numbers come from the shell table (tools/blender/contract.json); proportions are in lh_layout.py.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bigrig_chassis as C  # noqa: E402
import bigrig_gear as G  # noqa: E402
import bigrig_skin as S  # noqa: E402
import lh_cab  # noqa: E402
import lh_engine  # noqa: E402
import lh_layout as L  # noqa: E402
import lh_nose  # noqa: E402
import lh_rear  # noqa: E402
import toylib as tk  # noqa: E402
from bigrig_kit import Bag  # noqa: E402
from mathutils import Matrix  # noqa: E402


def main():
    tk.start()
    fenders, skins = lh_nose.fenders()
    cab, cab_skin = lh_cab.shell()
    cowl, cowl_skin = lh_cab.cowl()
    rear_fenders, rear_skins = lh_rear.rear_fenders()
    pieces = {
        "front fenders": fenders,
        "grille": lh_nose.grille(),
        "headlamps": lh_nose.headlamps(),
        "bumper mounts": lh_nose.bumper_mounts(),
        "cab": cab,
        "cowl": cowl,
        "windows": lh_cab.windows(cab_skin),
        "trims": lh_cab.trims(cab_skin),
        "gutter": lh_cab.gutter(cab_skin),
        "wipers": lh_cab.wipers(cab_skin),
        "mirrors": lh_cab.mirrors(cab_skin),
        "air cleaners": lh_cab.air_cleaners(),
        "gun collar": lh_cab.gun_mount(),
        "interior": lh_cab.interior(),
        "engine": lh_engine.engine(),
        "rails": lh_rear.rails(),
        "deck": lh_rear.deck(),
        "rear fenders": rear_fenders,
        "stack feet": lh_rear.stack_feet(),
        "side mounts": lh_rear.side_mounts(),
        "tail": lh_rear.tail(),
    }
    S.report(pieces)
    body = Bag()
    for piece in pieces.values():
        body.extend(piece)
    skins += rear_skins
    hood, hood_skins = lh_nose.hood_part()
    S.finish(hood, "Part_Hood", skins=hood_skins)
    S.finish(lh_nose.bumper(), "Part_FrontBumper")
    roof, roof_skins = lh_cab.roof_part()
    S.finish(roof, "Part_Topside", skins=roof_skins)
    S.finish(lh_rear.rear_bumper(), "Part_RearBumper")
    side = lh_rear.side_part()
    S.finish(side, "Part_SideRight")
    S.finish(Bag().extend(side, lh_nose.MIRROR), "Part_SideLeft")
    S.finish(body, "Body", at=(0, 0, 0), skins=skins + [cab_skin, cowl_skin])
    # what moves
    C.running_gear(L.FRONT_Y, L.REAR_Y, L.WHEEL_R, L.RAIL_X, L.RAIL_Z0, 0.98)
    pipe = C.stack(lh_rear.STACK, L.EXHAUSTS[1].z)
    # the stacks stand out against the room: they stay round for longer
    S.finish(pipe, "Exhaust_R", at=lh_rear.STACK, least=(0, 700, 420, 240))
    S.finish(Bag().extend(pipe, lh_nose.MIRROR), "Exhaust_L", at=lh_nose.MIRROR @ lh_rear.STACK, least=(0, 700, 420, 240))
    S.finish(lh_engine.fan(), "Spin_Z_Fan", at=lh_engine.FAN)
    for i, foot in enumerate(lh_cab.WHIPS):
        S.finish(Bag().extend(G.whip(1.0, "ColorPlastic#c4241c"), Matrix.Translation(foot)), f"Antenna_{i}", at=foot, least=(0, 100, 60, 40))
    print(f"  total {S.triangles()} triangles")
    tk.export("vehicles/longhaul")
    if tk.wants_preview():
        S.preview_wheels(L.WHEELS)
        tk.preview("vehicles/longhaul", views=("front", "side", "rear", "top"))


main()
