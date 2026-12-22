# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ridgeback, the rock crawler. Builds assets/models/vehicles/ridgeback.glb.

The parts are in the ridge_* modules next to this file; the form of the body is in ridge_shape.py.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import ridge_cabin  # noqa: E402
import ridge_cage  # noqa: E402
import ridge_chassis  # noqa: E402
import ridge_deck  # noqa: E402
import ridge_engine  # noqa: E402
import ridge_shape as shape  # noqa: E402
import ridge_shell  # noqa: E402
import ridge_trim  # noqa: E402
import toylib as tk  # noqa: E402
from crawler_fittings import antenna, weapon_ring  # noqa: E402
from crawler_kit import MIRROR  # noqa: E402
from crawler_model import Model  # noqa: E402

tk.start()
model = Model()
main, gate, lid, door = ridge_shell.pieces()
model.node("Body", [main, *gate, *ridge_cabin.build(), *ridge_trim.build(), *ridge_engine.build(), *ridge_deck.build(), ridge_cage.cage(),
                    *ridge_cage.snorkel(), weapon_ring(shape.MOUNT, 1.1, riser=shape.MOUNT_RISER), ridge_chassis.frame(), *ridge_chassis.gearbox(),
                    *ridge_chassis.skid_plate()], origin=(0, 0, 0))
model.node("Part_Hood", [lid, ridge_shell.louvres()])
hinges = ridge_trim.door_fittings().pieces()
model.node("Part_SideRight", [door, *hinges])
model.node("Part_SideLeft", [p.moved(MIRROR) for p in (door, *hinges)])
model.node("Part_FrontBumper", ridge_trim.front_bumper())
model.node("Part_RearBumper", ridge_trim.rear_bumper())
model.node("Part_Topside", ridge_cage.roof_rack())
# On the rim behind the cab: out of the circle of the guns, in front of the lids a missile rack swings out behind y -2.2.
antenna(model, "Antenna_0", (-1.18, -1.9, 2.86), high=1.75, flag="#ff6a13")
ridge_engine.fan(model)
ridge_chassis.running_gear(model)
model.report()
model.save("vehicles/ridgeback")
