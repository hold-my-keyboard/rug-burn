# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Skiff, the hover-skimmer of the Utility Loader class: `tools/game model vehicles/skiff --preview`."""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import skiff_deck as deck  # noqa: E402
import skiff_drive as drive  # noqa: E402
import skiff_hull as hull  # noqa: E402
import skiff_trim as trim  # noqa: E402
from loader_kit import *  # noqa: E402
from loader_kit.stand_ins import pad  # noqa: E402

STAGE, LIFT = (0, 1.93, drive.BOOM_Z), (0, 2.62, drive.BOOM_Z)


def ahead(at, distance):
    return (at[0], at[1] + distance, at[2])


def make():
    x, y, z = drive.JAW
    return [
        Node("Body", [
            hull.flanks(), hull.deck(), hull.transom(), hull.skirt(), hull.base(), trim.fins(), trim.pod_seat(), trim.hatch(),
            trim.walkway(), trim.fittings(), deck.turtle_deck(), deck.cockpit(), deck.driver(), deck.bay(), deck.lamps(), drive.motor(),
        ]),
        Node("Part_FrontBumper", trim.bow_fender(), "middle"),
        Node("Part_RearBumper", [drive.duct(), trim.stern_rail()], "middle"),
        Node("Part_Hood", hull.hood(), "middle"),
        Node("Part_Topside", deck.canopy(), "middle"),
        Node("Part_SideRight", trim.pod(), "middle"),
        Node("Part_SideLeft", trim.pod().mirror(), "middle"),
        deck.lift_fan(1), deck.lift_fan(-1), drive.propeller(), drive.rudder(1), drive.rudder(-1),
        trim.exhaust(1), trim.exhaust(-1), trim.aerial(),
        Node("LiftStage", drive.boom_stage(), STAGE),
        Socket("LiftStage_Open", ahead(STAGE, drive.REACH / 2)),
        Node("Lift", drive.boom(), LIFT),
        Socket("Lift_Open", ahead(LIFT, drive.REACH)),
        drive.jaw(1), drive.jaw(-1),
        Socket("Claw_R_Open", (x, y, z), parent="Lift", turn=(0, 0, -40)),
        Socket("Claw_L_Open", (-x, y, z), parent="Lift", turn=(0, 0, 40)),
    ]


def wheels():
    return [pad((x, y, w["pos"][2]), hull.PAD_R * 2) for (x, y), w in zip(hull.PADS, hull.C["wheels"])]


def checks(nodes):
    if "--clash" not in sys.argv:
        return
    body, bumper = nodes["Body"].parts, nodes["Part_FrontBumper"].parts
    steps = [ahead((0, 0, 0), drive.REACH * k / 8) for k in range(9)]
    clash([*nodes["Lift"].parts, *nodes["Claw_R"].parts, *nodes["Claw_L"].parts], [*body, *bumper], steps, "grapple")
    clash(nodes["LiftStage"].parts, [*body, *bumper], [ahead((0, 0, 0), s[1] / 2) for s in steps], "outer tube")
    here = [(0, 0, 0)]
    inside = [p for p in body if p.v[:, 1].min() > -0.1 and p.v[:, 1].max() < 1.30 and np.abs(p.v[:, 0]).max() < 0.6]
    clash(inside, nodes["Part_Topside"].parts, here, "cockpit and canopy")
    for a, b in (("Claw_R", "Claw_L"), ("Claw_R", "Lift"), ("Spin_Y_FanR", "Body"), ("Spin_Y_FanR", "Part_Hood"), ("Spin_Z_Prop", "Body"), ("Spin_Z_Prop", "Part_RearBumper")):
        clash(nodes[a].parts, nodes[b].parts, here, f"{a} and {b}")


VIEWS = {
    # name: (direction to the camera, distance, target, lens)
    "bow": ((-0.55, 1.0, 0.42), 4.6, (0, 2.7, 1.45), 50), "aft": ((0.65, -0.75, 0.75), 5.0, (0.2, -1.7, 1.8), 50),
    "drive": ((0.55, -1.0, 0.35), 4.2, (0, -2.7, 1.75), 50), "pod": ((1.0, 0.55, 0.3), 4.4, (1.6, -0.2, 1.4), 50),
    "cabin": ((-0.9, 0.5, 0.7), 4.6, (0, 0.3, 1.9), 50), "pit": ((0.35, -0.75, 0.95), 2.9, (0, 0.65, 1.75), 45), "pilot": ((-0.75, 1.0, 0.75), 2.9, (0, 0.55, 1.8), 50),
    "lamp": ((-0.45, 1.0, 0.15), 1.9, (-0.74, 3.0, 1.45), 60), "stern": ((-0.45, -1.0, 0.0), 3.2, (-1.0, -3.0, 1.35), 60),
    "bay": ((-0.25, 0.8, 1.0), 4.4, (0, 1.95, 1.4), 50),
}


if __name__ == "__main__":
    run("vehicles/skiff", make, wheels, checks, VIEWS)
