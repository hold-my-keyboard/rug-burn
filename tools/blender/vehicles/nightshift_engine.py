# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Under the vented hood of Nightshift: a straight six with twin cams and one large turbo."""

import math

import numpy as np

import muscle_mesh as mm
from muscle_kit import TAU, Group, bent, block, bolt, can, donut, lathe, letters, pipe_ring, plate, rbox, sweep, tube

RED = ("ColorPlastic", "#b3141f")
BLUE = ("ColorPlastic", "#1d5fc2")
WHITE = ("ColorPlastic", "#e6eaee")
CARBON, STEEL, ZINC = "BlackPlastic", "BrushedSteel", "ZincAlloy"
Y0, Y1 = 1.64, 2.60  # rear and front of the engine block
MID = (Y0 + Y1) / 2
TURBO = np.array([0.44, 2.30, 0.985])


def engine(out):
    long = Y1 - Y0
    out.add(rbox(0.36, long, 0.42, 0.03).at(0, MID, 0.72), ZINC)
    for k in range(6):
        out.add(rbox(0.38, 0.05, 0.24, 0.015).at(0, Y0 + 0.08 + 0.16 * k, 0.74), ZINC, rank=2)
    out.add(rbox(0.33, long + 0.02, 0.13, 0.02).at(0, MID, 0.985), ZINC)
    out.add(rbox(0.355, long + 0.03, 0.075, 0.028).at(0, MID, 1.075), *RED)
    for s in (-1, 1):
        out.add(rbox(0.115, long, 0.065, 0.028).at(s * 0.108, MID, 1.122), *RED)
        for y in np.linspace(Y0 + 0.04, Y1 - 0.04, 4):
            out.add(bolt(0.010, 0.012).at(s * 0.165, y, 1.108), STEEL, rank=2)
    out.add(rbox(0.085, long * 0.92, 0.03, 0.01).at(0, MID, 1.118), CARBON)
    word = letters("TURBO SIX", 0.075, 0.010, bold=0.003).turned(z=90)
    out.add(word.at(0.108, MID - 0.05, 1.153), "Chrome", rank=2)
    out.add(can(0.036, 0.03, 0.008, 16).at(-0.108, Y1 - 0.14, 1.150), "Chrome", rank=1)
    # Timing cover and belts at the front.
    out.add(rbox(0.36, 0.05, 0.46, 0.03).at(0, Y1 + 0.03, 0.86), CARBON)
    for x, z, r in ((0.0, 0.60, 0.10), (-0.24, 0.76, 0.065), (0.0, 0.84, 0.06), (0.22, 0.70, 0.05)):
        disc = lathe([(0, 0), (r, 0), (r, 0.010), (r * 0.88, 0.020), (r, 0.030), (r, 0.040), (0, 0.040)], 20)
        out.add(disc.turned(x=-90).at(x, Y1 + 0.055, z), STEEL, rank=1)
    belt = mm.outline([(-0.29, 0.80), (-0.29, 0.71), (0.0, 0.495), (0.27, 0.67), (0.25, 0.75), (0.02, 0.905)], 0.05, 1.0)
    out.add(sweep([(x, Y1 + 0.075, z) for x, z in belt], [(-0.011, -0.006), (0.011, -0.006), (0.011, 0.006), (-0.011, 0.006)], up=(0, 1, 0), closed=True), CARBON, rank=1)


def intake(out):
    """Plenum with six runners on the left, fed from the intercooler."""
    x, z = -0.42, 1.03
    out.add(can(0.088, 0.98, 0.03, 20).turned(x=-90).at(x, Y0, z), ZINC)
    for k in range(6):
        y = Y0 + 0.08 + 0.16 * k
        out.add(bent([(x + 0.03, y, z + 0.03), (x + 0.14, y, z + 0.05), (-0.15, y, 0.985)], 0.034, 0.06, 8), ZINC, rank=1)
    out.add(can(0.070, 0.10, 0.012, 18).turned(x=-90).at(x, Y0 + 0.98, z), "Gunmetal")
    out.add(bent([(x, Y1 + 0.10, z), (x, Y1 + 0.18, z - 0.01), (-0.60, 2.77, 0.90), (-0.70, 2.79, 0.80)], 0.052, 0.10, 12), STEEL)
    _coupler(out, (x, Y1 + 0.075, z), (0, 1, 0), 0.062)
    out.add(can(0.02, 0.05, 0.005, 10).at(x, Y1 - 0.2, z + 0.075), STEEL, rank=2)


def _coupler(out, at, direction, radius):
    """A blue hose piece with two clamps."""
    group = Group()
    group.add(can(radius, 0.09, 0.006, 16).at(0, 0, -0.045), *BLUE)
    for z in (-0.034, 0.022):
        group.add(pipe_ring(radius + 0.004, radius - 0.004, 0.012, 0.002, 16).at(0, 0, z), STEEL, rank=2)
    for p, slot, rank in group.items:
        out.items.append((p.facing(direction).at(*at), slot, rank))


def turbo(out):
    """Manifold, turbine, compressor, pipes and a cone filter on the right."""
    t = TURBO
    for k in range(6):
        y = Y0 + 0.08 + 0.16 * k
        out.add(bent([(0.15, y, 0.96), (0.27, y, 0.95), (0.36, (y + t[1] - 0.10) / 2, 0.93), (t[0] - 0.02, t[1] - 0.10, 0.94)], 0.028, 0.07, 7), "Copper", rank=1)
    # Turbine at the back, compressor at the front: two snails on one shaft.
    for y, slot, r, turn in ((t[1] - 0.10, "Gunmetal", 0.105, 1), (t[1] + 0.075, ZINC, 0.115, -1)):
        a = np.linspace(0, TAU * 0.92, 20)
        wire = 0.030 + 0.026 * a / a[-1]
        ring = np.column_stack([t[0] + turn * (r + 0.4 * wire) * np.cos(a), np.full(20, y), t[2] + (r + 0.4 * wire) * np.sin(a)])
        out.add(tube(ring, wire, 9), slot)
        out.add(can(r * 0.95, 0.10, 0.02, 20).turned(x=90).at(t[0], y + 0.05, t[2]), slot)
    out.add(can(0.055, 0.12, 0.005, 14).turned(x=90).at(t[0], t[1] + 0.05, t[2]), "Gunmetal", rank=1)
    out.add(can(0.068, 0.10, 0.010, 18).turned(x=-90).at(t[0], t[1] + 0.10, t[2]), ZINC)
    # Cone filter in front of the compressor.
    cone = lathe([(0.060, 0), (0.105, 0.03), (0.105, 0.05), (0.070, 0.24), (0.0, 0.25)], 22)
    out.add(cone.facing((0.25, 1, 0.12)).at(t[0], t[1] + 0.215, t[2]), *WHITE)
    for k in range(4):
        out.add(donut(0.101 - 0.008 * k, 0.005, 18, 4).at(0, 0, 0.075 + 0.045 * k).facing((0.25, 1, 0.12)).at(t[0], t[1] + 0.215, t[2]), CARBON, rank=2)
    out.add(can(0.072, 0.022, 0.006, 18).at(0, 0, 0.238).facing((0.25, 1, 0.12)).at(t[0], t[1] + 0.215, t[2]), RED[0], RED[1])
    # To the intercooler, down the front.
    out.add(bent([(t[0] + 0.13, t[1] + 0.075, t[2] - 0.02), (0.635, 2.42, 0.86), (0.66, 2.66, 0.82), (0.70, 2.80, 0.80)], 0.046, 0.10, 12), STEEL)
    _coupler(out, (0.640, 2.55, 0.838), (0.1, 1, -0.15), 0.056)
    # Wrapped downpipe.
    out.add(bent([(t[0], t[1] - 0.18, t[2]), (t[0], t[1] - 0.32, t[2] - 0.02), (0.42, 1.78, 0.78), (0.36, 1.70, 0.52)], 0.062, 0.10, 12), "Gunmetal")
    for k in range(5):
        out.add(donut(0.063, 0.007, 14, 4).facing((0, -1, -0.6 + 0.08 * k)).at(0.435, 1.985 - 0.045 * k, 0.945 - 0.035 * k), WHITE[0], "#b9ad93", rank=2)


def cooling(out):
    """Radiator tanks, cap, hoses and fan rings. The core belongs to the nose."""
    y = 2.80
    out.add(rbox(1.34, 0.085, 0.07, 0.02).at(0, y, 0.985), ZINC)
    out.add(can(0.042, 0.02, 0.006, 16).at(-0.36, y, 1.018), "Chrome", rank=1)
    out.add(bent([(0.20, y - 0.02, 0.985), (0.20, y - 0.10, 1.0), (0.10, Y1 + 0.06, 0.985)], 0.034, 0.05, 10), *BLUE)
    for x in (-0.31, 0.31):
        out.add(pipe_ring(0.185, 0.170, 0.05, 0.004, 26).turned(x=90).at(x, y - 0.03, 0.77), CARBON)


def fan(out):
    """Five blades around the origin, turning around Y."""
    for k in range(5):
        blade = plate(mm.outline([(0.03, -0.025), (0.158, -0.045), (0.160, 0.035), (0.03, 0.02)], 0.010, 1.0), 0.009, 0.0)
        out.add(blade.at(0, 0, -0.005).turned(x=26).turned(z=72 * k).facing((0, 1, 0)), CARBON)
    out.add(can(0.042, 0.035, 0.008, 14).at(0, 0, -0.018).facing((0, 1, 0)), "Gunmetal")


def ancillaries(out):
    """Strut towers with a brace across, battery, bottles, fuse box, brake booster."""
    for s in (-1, 1):
        out.add(can(0.125, 0.045, 0.012, 22).at(s * 0.60, 2.12, 1.150), "Gunmetal")
        out.add(plate(mm.outline([(s * 0.60 + 0.11 * math.cos(TAU * k / 6), 2.12 + 0.11 * math.sin(TAU * k / 6)) for k in range(6)], 0.02, 1.0), 0.014, 0.004).at(0, 0, 1.194), *BLUE)
        out.add(can(0.040, 0.030, 0.008, 12).at(s * 0.60, 2.12, 1.196), STEEL, rank=1)
        for k in range(3):
            a = TAU * k / 3 + 0.5
            out.add(bolt(0.012, 0.014).at(s * 0.60 + 0.078 * math.cos(a), 2.12 + 0.078 * math.sin(a), 1.206), STEEL, rank=2)
    out.add(bent([(-0.60, 2.12, 1.214), (-0.45, 2.12, 1.214), (-0.30, 2.12, 1.205), (0.30, 2.12, 1.205), (0.45, 2.12, 1.214), (0.60, 2.12, 1.214)], 0.021, 0.1, 9), *BLUE)
    # Battery and fuse box at the back left, bottles at the front left.
    out.add(rbox(0.22, 0.28, 0.20, 0.015).at(-0.58, 1.74, 0.98), CARBON)
    out.add(rbox(0.21, 0.27, 0.025, 0.008).at(-0.58, 1.74, 1.085), "ColorPlastic", "#e8c21a")
    for dy, color in ((-0.085, "#c4161c"), (0.085, "#1a1c20")):
        out.add(can(0.016, 0.026, 0.004, 10).at(-0.54, 1.74 + dy, 1.095), ZINC, rank=2)
        out.add(bent([(-0.54, 1.74 + dy, 1.118), (-0.44, 1.74 + dy, 1.13), (-0.36, 1.66 + dy, 0.96)], 0.012, 0.05, 6), "ColorPlastic", color, rank=1)
    out.add(rbox(0.17, 0.17, 0.20, 0.03).at(-0.60, 2.50, 0.93), *WHITE)
    out.add(can(0.034, 0.026, 0.007, 14).at(-0.60, 2.50, 1.028), *BLUE, rank=1)
    out.add(rbox(0.16, 0.22, 0.09, 0.015).at(0.60, 1.68, 1.06), CARBON, rank=1)
    booster = lathe([(0, 0), (0.09, 0), (0.125, 0.03), (0.125, 0.06), (0.08, 0.09), (0, 0.095)], 24)
    out.add(booster.facing((0, 1, 0)).at(-0.30, 1.53, 1.13), "Gunmetal", rank=1)
    out.add(can(0.035, 0.05, 0.008, 14).at(-0.30, 1.70, 1.14), *WHITE, rank=1)
    out.add(block(0.05, 0.12, 0.05).at(-0.30, 1.68, 1.12), ZINC, rank=1)


def build(out):
    for part in (engine, intake, turbo, cooling, ancillaries):
        part(out)
