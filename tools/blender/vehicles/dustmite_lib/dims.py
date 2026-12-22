# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Measurements of the Dustmite that more than one part needs. +X right, +Y forward, +Z up, in centimetres."""

# Tubes: main rails and cage, braces, small stuff.
MAIN, BRACE, THIN = 0.052, 0.040, 0.028

RAIL_X, RAIL_Z = 0.44, 0.72  # the two lower rails
BELT_X, BELT_Z = 0.625, 1.27  # the tube along the top of the side pods
ROOF_X, ROOF_Z = 0.55, 1.985
HOOP_Y = -0.86  # main hoop, behind the seat
SCREEN_FOOT, SCREEN_TOP = 0.80, 0.22  # raked hoop in front of the driver
SHOCK_Y = 1.50  # hoop over the nose that carries the front shocks
TAIL_Y = -2.00  # rear cross tube

# From the shell table.
RING = (0.0, -0.45, 2.12)
RING_R = 0.36
RACK = (0.0, -1.70, 1.69)
# Middle of the tubes that carry the pad of the missile rack. It stands behind the shocks and above the stays of the
# cage, so this shelf is higher and further back than the engine alone would ask for.
SHELF_Z = RACK[2] - 0.055
FRONT_WHEEL, FRONT_R = (1.22, 1.55, 0.60), 0.60
REAR_WHEEL, REAR_R = (1.20, -1.45, 0.66), 0.66
LAMP = (0.45, 1.95, 1.12)
TAIL_LAMP = (0.50, -2.00, 1.10)
EXHAUST = (0.68, -2.25, 1.02)  # beside a weapon at the rear mount, which reaches x 0.54

# The engine: crankshaft and fan both run along the car.
CRANK_Z, FAN_Z = 0.95, 1.255
ENGINE_FRONT, ENGINE_BACK = -1.46, -1.84
PULLEY_Y = -1.905

# Colours that are not paint.
SPRING = "#f2b01e"
STRAP = "#c22a22"
FLAG = "#ff6a10"
RUBBER_CAP = "#c9332a"
WIRE_RED, WIRE_BLUE = "#c8281e", "#2a62b8"


def screen_y(z):
    """How far forward the raked front hoop is at height z."""
    share = (z - BELT_Z) / (ROOF_Z - BELT_Z)
    return SCREEN_FOOT + (SCREEN_TOP - SCREEN_FOOT) * share
