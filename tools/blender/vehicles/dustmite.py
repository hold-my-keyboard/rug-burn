# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Dustmite: a tube-frame dune buggy the size of a thumb.

tools/game model vehicles/dustmite --preview [--views=front,rear] [--level=1] [--without=Part_] [--no-wheels]
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from buggy_kit import Vehicle
from dustmite_lib import bodywork, chassis, cockpit, details, engine, frame
from dustmite_lib import dims as D


def body(m):
    frame.body_frame(m)
    frame.belly(m)
    frame.ring(m)
    frame.rack(m)
    chassis.steering(m)
    cockpit.interior(m)
    engine.engine(m)
    details.lights(m)
    details.antenna_arm(m)


car = Vehicle("dustmite")
car.add("Body", body, (0, 0, 0))
car.add("Part_Hood", bodywork.nose)
car.add("Part_SideRight", bodywork.pod_right)
car.add("Part_SideLeft", bodywork.pod_left)
car.add("Part_Topside", bodywork.roof)
car.add("Part_FrontBumper", details.front_bumper)
car.add("Part_RearBumper", details.rear_bumper)
car.add("Exhaust_0", engine.stinger, (0.30, -2.05, 0.735))
car.add("Antenna_0", details.antenna, details.ANTENNA_FOOT)
car.add("Spin_Z_Fan", engine.fan, (0, D.PULLEY_Y, D.FAN_Z))
car.add("Spin_Z_Crank", engine.crank_pulley, (0, D.PULLEY_Y, D.CRANK_Z))
chassis.add(car)
car.build()
car.finish()
