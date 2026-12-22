# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Big Gulch, the monster pickup. Builds assets/models/vehicles/big_gulch.glb.

The parts are in the gulch_* modules next to this file; the form of the body is in gulch_shape.py.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import gulch_bed  # noqa: E402
import gulch_cabin  # noqa: E402
import gulch_chassis  # noqa: E402
import gulch_engine  # noqa: E402
import gulch_shell  # noqa: E402
import gulch_trim  # noqa: E402
import toylib as tk  # noqa: E402
from crawler_fittings import antenna  # noqa: E402
from crawler_kit import MIRROR  # noqa: E402
from crawler_model import Model  # noqa: E402

tk.start()
model = Model()
main, gate, lid, fender = gulch_shell.pieces()
model.node("Body", [main, *gate, *gulch_cabin.build(), *gulch_trim.build(), *gulch_engine.build(), *gulch_bed.box(), gulch_bed.wheelhouses(),
              gulch_bed.cargo(), gulch_chassis.frame(), *gulch_chassis.gearbox(), *gulch_chassis.skid_plate()], origin=(0, 0, 0))
model.node("Part_Hood", [lid])
model.node("Part_SideRight", [fender])
model.node("Part_SideLeft", [fender.moved(MIRROR)])
model.node("Part_FrontBumper", gulch_trim.front_bumper())
model.node("Part_RearBumper", gulch_trim.rear_bumper())
model.node("Part_Topside", [gulch_bed.roll_bar()])
model.node("Exhaust_R", [gulch_bed.stack(True)], origin=(1.15, -1.12, 2.5))
model.node("Exhaust_L", [gulch_bed.stack(False)], origin=(-1.15, -1.12, 2.5))
# On the bed rail in front of the missile rack: its lids swing out over the rails behind y -2.0.
antenna(model, "Antenna_0", (-1.2, -1.85, 3.25), high=1.6)
gulch_engine.fan(model)
gulch_chassis.running_gear(model)
model.report()
model.save("vehicles/big_gulch")
