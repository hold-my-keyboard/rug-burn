# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Forkful, the forklift of the Utility Loader class: `tools/game model vehicles/forkful --preview`."""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import forkful_body as body  # noqa: E402
import forkful_cab as cab  # noqa: E402
import forkful_mast as mast  # noqa: E402
import forkful_parts as parts  # noqa: E402
from loader_kit import *  # noqa: E402
from loader_kit.stand_ins import mecanum  # noqa: E402

LIFT = (0, mast.CARRIAGE, 0.52)
STAGE = (0, mast.Y, mast.FOOT)


def raised(at, height):
    return (at[0], at[1], at[2] + height)


def make():
    return [
        Node("Body", [
            body.tail(), body.cowl(), body.floor(), body.underbody(), body.axle_slots(), body.fenders(),
            parts.battery(), parts.hydraulics(), mast.outer(), cab.guard(), cab.seat(), cab.controls(), cab.driver(), cab.lamps(),
        ]),
        Node("Part_FrontBumper", parts.bumper_front(), "middle"),
        Node("Part_RearBumper", parts.bumper_rear(), "middle"),
        Node("Part_Hood", body.cowl_hood(), "middle"),
        Node("Part_Topside", cab.roof(), "middle"),
        Node("Part_SideRight", parts.pannier(), "middle"),
        Node("Part_SideLeft", parts.pannier().mirror(), "middle"),
        Node("LiftStage", mast.stage(), STAGE),
        Socket("LiftStage_Open", raised(STAGE, mast.TRAVEL / 2)),
        Node("Lift", mast.carriage(), LIFT),
        Socket("Lift_Open", raised(LIFT, mast.TRAVEL)),
        Node("Forks", mast.forks(), LIFT, parent="Lift"),
        cab.beacon(), cab.exhaust(), cab.aerial(),
    ]


def wheels():
    return [mecanum(w["pos"], w["radius"], w["width"]) for w in body.WHEELS]


def checks(nodes):
    inside_wheel(nodes, body.WHEELS)
    if "--clash" in sys.argv:
        # Rods live inside barrels and rollers inside rails; everything else has to pass freely.
        whole = [p for p in nodes["Body"].parts if p.slot[0] not in ("TrimPaint",)]
        steps = [(0, 0, mast.TRAVEL * k / 6) for k in range(7)]
        clash([*nodes["Lift"].parts, *nodes["Forks"].parts], whole, steps, "carriage and forks")
        clash(nodes["LiftStage"].parts, whole, [(0, 0, h / 2) for _, _, h in steps], "inner stage")


VIEWS = {
    # name: (direction to the camera, distance, target, lens)
    "seat": ((-0.9, -0.55, 0.75), 4.6, (0, 0.0, 2.0), 50), "dash": ((-0.25, -1.0, 0.45), 3.2, (0.1, 0.7, 2.0), 50),
    "mast": ((0.75, 1.0, 0.3), 5.2, (0, 1.9, 2.0), 50), "back": ((0.5, -1.0, 0.5), 4.8, (0, -2.4, 1.5), 50),
    "door": ((1.0, 0.15, 0.25), 3.6, (1.3, -0.3, 1.2), 50), "rest": ((0.3, -1.0, 0.35), 3.6, (0, -0.95, 2.6), 50),
    "driver": ((1.0, 0.35, 0.35), 4.6, (0, -0.1, 2.5), 50), "feet": ((-1.0, 0.0, 0.3), 3.6, (0, 0.2, 1.8), 50),
}


if __name__ == "__main__":
    run("vehicles/forkful", make, wheels, checks, VIEWS)
