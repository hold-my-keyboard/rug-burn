# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Zipline: an RC stunt car with a thin painted body, a big wing and every bit of its works on show.

tools/game model vehicles/zipline --preview [--views=front,rear] [--level=1] [--without=Part_] [--no-wheels]
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from buggy_kit import Vehicle
from zipline_lib import cabin, chassis, extras, legs, shell


def body(m):
    chassis.body(m)
    legs.roll_bars(m)
    extras.stays(m)
    extras.cradle(m)
    extras.antenna_arm(m)
    shell.cab(m)
    cabin.interior(m)


car = Vehicle("zipline")
car.add("Body", body, (0, 0, 0))
car.add("Part_Hood", shell.nose)
car.add("Part_SideRight", shell.pod)
car.add("Part_SideLeft", shell.pod_left)
car.add("Part_Topside", extras.wing)
car.add("Part_FrontBumper", extras.foam_bumper)
car.add("Part_RearBumper", extras.wheelie_bar)
car.add("Exhaust_0", extras.rocket, extras.ROCKET_FOOT)
car.add("Antenna_0", extras.antenna, extras.ANTENNA_FOOT)
car.add("Spin_Y_Fan", chassis.fan, chassis.FAN)
car.add("Spin_X_Spur", chassis.spur, chassis.SPUR)
legs.links(car)
car.build()
car.finish()
