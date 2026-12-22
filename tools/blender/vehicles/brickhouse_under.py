# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Below Brickhouse: the toy's base plate with its moulded relief, exhaust, axle and arms, and the bulkheads that
separate engine bay, cabin and trunk."""

import math

import numpy as np

import muscle_chassis as chassis
import muscle_mesh as mm
import muscle_parts as mp
from brickhouse_shape import ARCH_FRONT, ARCH_REAR, BROWN, SADDLE, C, side, sill, top
from muscle_kit import bent, bolt, can, lathe, plate, rbox, sweep, tube

FLOOR = 0.435  # underside of the base plate
PLATE = 0.095
WELL_FRONT, WELL_REAR = 0.73, 0.80  # inner walls of the wheel wells; the steered wheels need more room
STEEL = "BrushedSteel"
ARM_X = 0.54  # pivot of the front arms


def _half(y):
    return float(side(y, sill(y) + 0.03)) - 0.165


def base_plate(out):
    """Two castings, before and behind the rear axle, riveted into the body."""
    f0, f1 = chassis.chord(ARCH_FRONT, 0.47)
    r0, r1 = chassis.chord(ARCH_REAR, 0.47)

    def run(a, b, n):
        return [(_half(y), y) for y in np.linspace(a, b, n)]

    front, rear = WELL_FRONT - 0.03, WELL_REAR - 0.03
    right = [(0.86, 3.20), *run(3.12, f1, 3), (front, f1), (front, f0), *run(f0, r1, 12), (rear, r1), (rear, -1.80)]
    out.add(chassis.base_board(right, FLOOR, PLATE), "ZincAlloy")
    chassis.parting_line(out, right, FLOOR + PLATE / 2)
    right = [(rear, -2.40), (rear, r0), *run(r0, -3.10, 3), (0.95, -3.24)]
    out.add(chassis.base_board(right, FLOOR, PLATE), "ZincAlloy")
    # Tunnel over the axle.
    out.add(rbox(2 * WELL_REAR - 0.02, 0.62, 0.04, 0.012).at(0, -2.10, 1.06), "BlackPlastic")
    for y in (-1.80, -2.40):
        out.add(rbox(2 * WELL_REAR - 0.02, 0.04, 0.58, 0.012).at(0, y, 0.79), "BlackPlastic")


def relief(out):
    """What is moulded into the plate: frame rails, ribs, oil pan, gearbox, drive shaft, tank, names."""
    down = FLOOR
    zinc = "ZincAlloy"
    for s in (-1, 1):
        out.add(rbox(0.13, 3.1, 0.07, 0.022).at(s * 0.60, -0.10, down - 0.018), zinc)
        out.add(rbox(0.13, 0.72, 0.07, 0.022).at(s * 0.60, -2.80, down - 0.018), zinc)
        for k in range(6):
            y = 0.90 - 0.35 * k
            out.add(rbox(0.36, 0.045, 0.030, 0.013).at(s * 0.93, y, down - 0.004), zinc, rank=1)
        # Pinch weld along the sill.
        out.add(rbox(0.022, 2.35, 0.035, 0.006).at(s * 1.17, 0.10, down - 0.008), zinc, rank=1)
        # Jacking points.
        for y in (1.10, -1.02):
            out.add(can(0.055, 0.03, 0.008, 16).turned(x=180).at(s * 1.05, y, down + 0.004), zinc, rank=1)
    for y in (1.30, -1.28):
        out.add(rbox(1.10, 0.13, 0.055, 0.02).at(0, y, down - 0.012), zinc)
    pan = rbox(0.44, 0.72, 0.17, 0.04).at(0, 2.05, down - 0.045)
    out.add(pan, zinc)
    for k in range(5):
        out.add(rbox(0.36, 0.022, 0.02, 0.008).at(0, 1.80 + 0.12 * k, down - 0.132), zinc, rank=2)
    out.add(can(0.026, 0.03, 0.006, 10).turned(x=180).at(0.0, 1.76, down - 0.12), STEEL, rank=2)
    gearbox = lathe([(0, 0), (0.24, 0), (0.24, 0.10), (0.17, 0.20), (0.15, 0.62), (0.11, 0.68), (0.09, 0.86), (0, 0.86)], 20)
    out.add(gearbox.turned(x=90).at(0, 1.62, down + 0.055), zinc)
    for k in range(4):
        out.add(can(0.166 - 0.004 * k, 0.02, 0.005, 20).turned(x=90).at(0, 1.38 - 0.11 * k, down + 0.055), zinc, rank=2)
    out.add(tube([(0, 0.80, down + 0.012), (0, -1.70, down + 0.012), (0, -1.93, 0.60)], 0.052, 12), STEEL)
    for y in (0.72, -1.62):
        out.add(can(0.075, 0.09, 0.016, 14).turned(x=90).at(0, y, down + 0.012), zinc, rank=1)
    tank = rbox(1.06, 0.60, 0.15, 0.04).at(0, -2.86, down - 0.03)
    out.add(tank, zinc)
    for x in (-0.30, 0.0, 0.30):
        out.add(rbox(0.04, 0.56, 0.02, 0.008).at(x, -2.86, down - 0.108), zinc, rank=1)
    for x in (-0.42, 0.42):
        out.add(rbox(0.05, 0.62, 0.012, 0.004).at(x, -2.86, down - 0.108), STEEL, rank=2)
    for y in (2.72, -1.46):
        chassis.toy_rivet(out, y, down)
    chassis.peg_hole(out, 0.46, 2.72, down)
    out.add(chassis.floor_text("RUG BURN 1:64", 0.155, 0.345, -0.10, down, 90), zinc, rank=1)
    out.add(chassis.floor_text("BRICKHOUSE", 0.19, -0.345, -0.10, down, 90), zinc, rank=1)
    out.add(chassis.floor_text("No. 064", 0.12, 0, 3.02, down), zinc, rank=2)


def exhaust(out):
    """Two pipes from the headers over the axle to the tips under the bumper."""
    for s in (-1, 1):
        z = 0.375
        line = [
            (s * 0.33, 1.60, 0.60), (s * 0.27, 1.30, z), (s * 0.22, 0.60, z), (s * 0.22, -0.72, z), (s * 0.36, -1.02, z),
            (s * 0.40, -1.58, z), (s * 0.44, -1.86, 0.70), (s * 0.44, -2.10, 0.99), (s * 0.50, -2.34, 0.70),
            (s * 0.75, -2.62, 0.44), (s * 0.75, -3.36, 0.42),
        ]
        out.add(bent(line, 0.052, 0.14, 8), STEEL)
        muffler = rbox(0.24, 0.62, 0.15, 0.045).at(s * 0.38, -1.27, z + 0.01)
        out.add(muffler, STEEL)
        for y in (-0.99, -1.55):
            out.add(rbox(0.25, 0.022, 0.16, 0.01).at(s * 0.38, y, z + 0.01), STEEL, rank=2)
        tip = mp.exhaust_tip(0.092, 0.26)
        out.extend(tip.moved(s * 0.75, -3.60, 0.42))
        out.add(rbox(0.05, 0.03, 0.16, 0.008).at(s * 0.75, -3.20, 0.50), "BlackPlastic", rank=2)


def bulkheads(out):
    """Firewall, rear wall, cabin floor and the shelf under the rear window."""
    for y in (1.10, -1.42):
        out.add(chassis.wall(side, top, y, 0.52), "BlackPlastic")
    out.add(rbox(2.30, 2.50, 0.035, 0.012).at(0, -0.17, 0.555), *BROWN)
    shelf = [(-1.02, -2.28), (1.02, -2.28), (1.08, -1.43), (-1.08, -1.43)]
    out.add(plate(np.array(shelf), 0.03, 0.0).at(0, 0, 1.37), *SADDLE)


# ---------------------------------------------------------------------------------------------
# Moving parts, in the coordinates of the car.


def rear_axle(out):
    """A solid axle with its differential, brake drums at the ends."""
    y, z = C["wheels"][2]["pos"].y, C["wheels"][2]["pos"].z
    for s in (-1, 1):
        shaft = lathe([(0, 0), (0.085, 0), (0.075, 0.10), (0.062, 0.18), (0.062, 0.66), (0.085, 0.68), (0.085, 0.72), (0, 0.72)], 18)
        out.add(shaft.turned(y=s * 90).at(s * 0.14, y, z), "Gunmetal")
        out.add(rbox(0.10, 0.17, 0.05, 0.012).at(s * 0.56, y, z - 0.075), "Gunmetal", rank=1)
        for dy in (-0.055, 0.055):
            out.add(tube([(s * 0.53, y + dy, z - 0.10), (s * 0.53, y + dy, z + 0.075), (s * 0.59, y + dy, z + 0.075), (s * 0.59, y + dy, z - 0.10)], 0.011, 6), STEEL, rank=2)
    pumpkin = lathe([(0, -0.17), (0.10, -0.16), (0.165, -0.10), (0.19, 0.0), (0.165, 0.10), (0.10, 0.16), (0, 0.17)], 24)
    out.add(pumpkin.turned(y=90).at(0, y, z), "Gunmetal")
    cover = can(0.15, 0.045, 0.016, 24)
    out.add(cover.facing((0, -1, 0)).at(0, y - 0.155, z), "Chrome")
    for k in range(8):
        a = math.tau * k / 8
        out.add(bolt(0.012, 0.014).facing((0, -1, 0)).at(0.125 * math.cos(a), y - 0.196, z + 0.125 * math.sin(a)), STEEL, rank=2)
    nose = lathe([(0, 0), (0.10, 0), (0.07, 0.10), (0.06, 0.16), (0, 0.16)], 18)
    out.add(nose.facing((0, 1, 0)).at(0, y + 0.13, z), "Gunmetal")


def leaf_springs(out):
    for s in (-1, 1):
        for k, half in enumerate((0.62, 0.46, 0.30)):
            ys = np.linspace(-half, half, 9)
            line = [(s * 0.56, -2.10 + y, 0.50 - 0.022 * k + 0.10 * (y / 0.62) ** 2) for y in ys]
            out.add(sweep(line, [(-0.035, -0.009), (0.035, -0.009), (0.035, 0.009), (-0.035, 0.009)]), "Gunmetal", rank=1)


def moving_parts():
    """Axle, front arms and all struts, each with its origin where it turns."""
    rear, front = C["wheels"][2]["pos"], C["wheels"][1]["pos"]
    axle = mm.Node("Axle_R", (0, rear.y, rear.z))
    rear_axle(axle.parts)
    made = [axle]
    for s, name in ((-1, "L"), (1, "R")):
        arm = mm.Node(f"Arm_F{name}", (s * ARM_X, front.y, front.z))
        chassis.wishbone(arm.parts, C["wheels"][1], s, ARM_X)
        made.append(arm)
        made.append(chassis.strut_node(f"Shock_F{name}", (s * 0.62, front.y + 0.02, 1.215), np.array([s * 0.74, front.y, front.z + 0.02])))
        made.append(chassis.strut_node(f"Shock_R{name}", (s * 0.62, rear.y + 0.17, 0.99), np.array([s * 0.66, rear.y + 0.05, rear.z + 0.02])))
    return made
