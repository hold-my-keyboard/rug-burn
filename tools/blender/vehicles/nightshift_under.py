# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Below Nightshift: base plate with its relief, one big exhaust, light strips, arms and struts on all four
wheels, and the bulkheads between engine, cabin and trunk."""

import numpy as np

import muscle_chassis as chassis
import muscle_mesh as mm
from muscle_kit import bent, bolt, can, lathe, plate, rbox, tube
from nightshift_shape import ARCH_FRONT, ARCH_REAR, BARE, GREY, C, side, sill, top

FLOOR = 0.385  # underside of the base plate
PLATE = 0.085
WELL_FRONT, WELL_REAR = 0.70, 0.80  # inner walls of the wheel wells; the steered wheels need more room
STEEL, ZINC, CARBON = "BrushedSteel", "ZincAlloy", "BlackPlastic"
GLOW = "EnergyGlow"
BLUE = ("ColorPlastic", "#1d5fc2")


def _half(y):
    return float(side(y, sill(y) + 0.03)) - 0.165


def base_plate(out):
    """One casting from bumper to bumper, cut out around the wheels."""
    f0, f1 = chassis.chord(ARCH_FRONT, 0.42)
    r0, r1 = chassis.chord(ARCH_REAR, 0.42)

    def run(a, b, n):
        return [(_half(y), y) for y in np.linspace(a, b, n)]

    front, rear = WELL_FRONT - 0.03, WELL_REAR - 0.03
    right = [(0.90, 2.98), *run(2.88, f1, 2), (front, f1), (front, f0), *run(f0, r1, 10), (rear, r1), (rear, r0), *run(r0, -2.80, 2), (0.95, -2.90)]
    out.add(chassis.base_board(right, FLOOR, PLATE), ZINC)
    chassis.parting_line(out, right, FLOOR + PLATE / 2)


def relief(out):
    """What is moulded into the plate: tray ribs, sump, gearbox, shaft, cradles, tank, names."""
    down = FLOOR
    # Flat panels with ribs between the axles.
    for s in (-1, 1):
        for y in (0.80, -0.06, -0.92):
            ring = mm.outline([(s * 0.50, y - 0.36), (s * 1.08, y - 0.36), (s * 1.08, y + 0.36), (s * 0.50, y + 0.36)][::s], 0.06, 1.0)
            out.add(plate(ring, 0.020, 0.008).turned(y=180).scaled(-1, 1, 1).at(0, 0, down + 0.004), ZINC, rank=1)
            for k in range(3):
                out.add(rbox(0.44, 0.030, 0.022, 0.009).turned(z=s * 18).at(s * 0.79, y - 0.19 + 0.19 * k, down - 0.018), ZINC, rank=2)
        out.add(rbox(0.10, 2.70, 0.06, 0.02).at(s * 0.40, -0.10, down - 0.012), ZINC)
    out.add(rbox(0.46, 0.80, 0.13, 0.035).at(0, 2.08, down - 0.030), ZINC)
    for k in range(6):
        out.add(rbox(0.38, 0.020, 0.020, 0.007).at(0, 1.80 + 0.11 * k, down - 0.098), ZINC, rank=2)
    gearbox = lathe([(0, 0), (0.22, 0), (0.22, 0.08), (0.16, 0.18), (0.13, 0.55), (0.09, 0.62), (0.075, 0.80), (0, 0.80)], 20)
    out.add(gearbox.turned(x=90).at(0, 1.60, down + 0.055), ZINC)
    out.add(tube([(0, 0.85, down + 0.012), (0, -1.72, down + 0.012)], 0.046, 12), STEEL)
    for y in (0.78, -0.45, -1.66):
        out.add(can(0.068, 0.08, 0.014, 14).turned(x=90).at(0, y, down + 0.012), ZINC, rank=1)
    # Rear cradle with the differential.
    out.add(rbox(1.30, 0.10, 0.07, 0.022).at(0, -1.76, down - 0.014), ZINC)
    out.add(rbox(1.30, 0.10, 0.07, 0.022).at(0, -2.36, down - 0.014), ZINC)
    for s in (-1, 1):
        out.add(rbox(0.10, 0.56, 0.06, 0.02).at(s * 0.60, -2.06, down - 0.012), ZINC)
    out.add(rbox(0.34, 0.44, 0.15, 0.05).at(0, -2.02, down - 0.03), "Gunmetal")
    for k in range(5):
        out.add(rbox(0.022, 0.34, 0.022, 0.008).at(-0.10 + 0.05 * k, -2.02, down - 0.108), "Gunmetal", rank=2)
    for y in (2.62, -1.28):
        chassis.toy_rivet(out, y, down)
    chassis.peg_hole(out, -0.46, 2.62, down)
    out.add(chassis.floor_text("RUG BURN 1:64", 0.135, 0.135, 0.02, down, 90), ZINC, rank=1)
    out.add(chassis.floor_text("NIGHTSHIFT", 0.170, -0.20, 0.02, down, 90), ZINC, rank=1)


def exhaust(out):
    """One pipe down the left of the tunnel into a big can lying across the tail."""
    z = 0.335
    line = [(0.36, 1.72, 0.52), (0.32, 1.45, z), (0.29, 0.90, z), (0.29, -1.36, z), (0.36, -1.66, z), (0.36, -2.40, z + 0.01), (0.20, -2.66, 0.47)]
    out.add(bent(line, 0.055, 0.14, 10), STEEL)
    for y, length in ((0.35, 0.42), (-0.80, 0.34)):
        out.add(can(0.088, length, 0.03, 18).turned(x=90).at(0.29, y + length / 2, z), STEEL)
    out.add(can(0.165, 1.02, 0.035, 26).turned(y=90).at(-0.36, -2.76, 0.52), STEEL)
    for x in (-0.22, 0.12, 0.50):
        out.add(can(0.170, 0.03, 0.006, 26).turned(y=90).at(x, -2.76, 0.52), "Gunmetal", rank=1)
    out.add(bent([(0.60, -2.76, 0.50), (0.80, -2.78, 0.47), (0.80, -3.05, 0.41), (0.80, -3.24, 0.40)], 0.085, 0.10, 14), STEEL)


def glow(out):
    """Light strips in dark channels along both sides, behind the splitter and before the diffuser."""
    for s in (-1, 1):
        ys = np.linspace(1.18, -1.14, 5)
        line = np.array([(s * (_half(y) + 0.045), y, FLOOR - 0.012) for y in ys])
        out.add(tube(line, 0.019, 7), GLOW)
        for y in (1.20, 0.40, -0.38, -1.16):
            out.add(rbox(0.055, 0.045, 0.045, 0.012).at(s * (_half(y) + 0.045), y, FLOOR), CARBON, rank=1)
    for y, x in ((2.86, 0.62), (-2.54, 0.55)):
        out.add(tube([(-x, y, FLOOR - 0.012), (0, y, FLOOR - 0.012), (x, y, FLOOR - 0.012)], 0.019, 7), GLOW)
        for s in (-1, 1):
            out.add(rbox(0.045, 0.055, 0.045, 0.012).at(s * x, y, FLOOR), CARBON, rank=1)


def bulkheads(out):
    out.add(chassis.wall(side, top, 1.50, 0.48), CARBON)
    out.add(chassis.wall(side, top, -1.32, 0.48), CARBON)
    out.add(rbox(2.24, 2.80, 0.035, 0.012).at(0, 0.09, 0.505), *GREY)
    # Luggage floor under the rear window, and the boot tray behind it.
    shelf = [(-1.02, -2.05), (1.02, -2.05), (1.06, -1.33), (-1.06, -1.33)]
    out.add(plate(np.array(shelf), 0.03, 0.0).at(0, 0, 1.10), *GREY)
    out.add(rbox(2.04, 0.03, 0.26, 0.0).at(0, -2.04, 1.225), *BARE)


def number(out):
    """The casting number near the front rivet."""
    out.add(chassis.floor_text("No. 065", 0.10, 0.44, 2.62, FLOOR), ZINC, rank=2)
    for s in (-1, 1):
        out.add(bolt(0.024, 0.016).turned(x=180).at(s * 0.80, 2.90, FLOOR + 0.002), STEEL, rank=2)


def moving_parts():
    """Arms and struts of all four wheels."""
    made = []
    for s, name in ((-1, "L"), (1, "R")):
        for end, wheel, arch_top in (("F", C["wheels"][1], 1.17), ("R", C["wheels"][3], 1.20)):
            p = wheel["pos"]
            inner = 0.52
            arm = mm.Node(f"Arm_{end}{name}", (s * inner, p.y, p.z))
            chassis.wishbone(arm.parts, wheel, s, inner, color=BLUE)
            made.append(arm)
            made.append(chassis.strut_node(
                f"Shock_{end}{name}", (s * 0.60, p.y + 0.02, arch_top), np.array([s * 0.74, p.y, p.z + 0.02]), 0.076, ("ColorPlastic", "#e8c21a"),
            ))
    return made
