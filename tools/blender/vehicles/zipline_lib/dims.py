# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Shared numbers of the Zipline. Blender axes: x right, y forward, z up, centimetres, ground at z = 0."""

import toylib as tk

_C = tk.contract("zipline")

# Chassis plate and the frame on it.
PLATE_Z = 0.55  # middle of the plate
PLATE = 0.055
FRONT_TOWER_Y, REAR_TOWER_Y = 1.40, -1.36
GEAR_FRONT, GEAR_REAR = 1.65, -1.60  # diff boxes, at the axles
MOTOR = (0.0, -1.93, 1.075)
MOTOR_R = 0.135

# The gun ring in the roof, the pad for rack weapons.
RING = (_C["primary_mount"][0], _C["primary_mount"][1], _C["primary_mount"][2])
RING_R = 0.5 * _C["mount_scale"]
RACK = tuple(_C["rack_mount"])
REAR_MOUNT = tuple(_C["rear_mount"])

FRONT_WHEEL = tuple(_C["wheels"][1]["pos"])
REAR_WHEEL = tuple(_C["wheels"][3]["pos"])
LAMP = tuple(_C["headlights"][1])
TAIL_LAMP = tuple(_C["taillights"][1])
EXHAUST = tuple(_C["exhausts"][0])

# Colours of anodised metal and moulded parts. Paint always comes from the player.
ANODISED = "#2f7fe0"
SPRING = "#a8f01c"
FOAM = "#26272b"
KRAFT = "#b98a56"
LABEL = "#ece6d6"
WIRES = ("#e8641c", "#2a62d8", "#e8c81c")
TUBE = "#f2e21c"
RED = "#d02a1c"
