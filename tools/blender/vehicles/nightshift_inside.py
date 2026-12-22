# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The cabin of Nightshift: stripped out, two bucket seats with harnesses, roll cage, gas bottles in the back."""

import math

import numpy as np

import muscle_parts as mp
from muscle_kit import Group, ball, bent, block, can, lathe, pipe_ring, rbox, sweep, tube
from nightshift_shape import cabin_top

FLOOR = 0.525
CAGE = "TrimPaint"
CLOTH = "InteriorDark"
RED = ("ColorPlastic", "#c4161c")
WHITE = ("ColorPlastic", "#eceff2")
BLUE = ("ColorPlastic", "#1b5fc4")
PIPE = 0.029
SEAT_X, SEAT_Y = 0.52, -0.12
SUNK = 0.06  # the seats stand this deep in the floor, which keeps the helmet inside the cage
WHEEL = dict(hub=(-SEAT_X, 0.40, 1.16), direction=(0, -1, 0.35), radius=0.215, dish=0.075)


def seats(out):
    unit = mp.bucket_seat((CLOTH, None), ("ColorPlastic", "#2c63d6"), shell=("Gunmetal", None), belts=RED)
    grown = Group()
    grown.items = [(p.scaled(1.30), slot, r) for p, slot, r in unit.items]
    for x in (-SEAT_X, SEAT_X):
        out.extend(grown.moved(x, SEAT_Y, FLOOR - SUNK))
        # Harness over the shoulders, back to the cage.
        for s in (-1, 1):
            line = [(x + s * 0.07, -0.39, 1.30), (x + s * 0.075, -0.58, 1.26), (x + s * 0.08, -0.73, 1.185)]
            out.add(sweep(line, [(-0.030, -0.004), (0.030, -0.004), (0.030, 0.004), (-0.030, 0.004)]), *RED, rank=1)


def driver(out):
    """A pale suit, because everything around it is dark."""
    heels = [(-SEAT_X - 0.13, 0.80, FLOOR + 0.02), (-SEAT_X + 0.13, 0.80, FLOOR + 0.02)]
    hip = (-SEAT_X, SEAT_Y - 0.045, 0.705)
    out.extend(mp.driver_at(hip, heels=heels, size=0.75, suit="ColorPlastic#dfe3e8", stripe="ColorPlastic#2c63d6", **WHEEL))


def cage(out):
    """Main hoop with diagonal, roof rails down the pillars, rear stays, harness bar and door bars."""
    y0, roof = -0.74, 1.645
    hoop = [(1.00, y0, FLOOR), (0.96, y0, 1.32), (0.79, y0, roof), (-0.79, y0, roof), (-0.96, y0, 1.32), (-1.00, y0, FLOOR)]
    out.add(bent(hoop, PIPE, 0.12, 9), CAGE)
    out.add(tube([(-0.955, y0, 1.18), (0.955, y0, 1.18)], PIPE * 0.9, 8), CAGE)
    out.add(tube([(-0.80, y0 - 0.005, 1.60), (0.93, y0 - 0.005, 0.66)], PIPE * 0.9, 8), CAGE)
    out.add(tube([(-0.80, 0.33, 1.64), (0.80, 0.33, 1.64)], PIPE * 0.9, 8), CAGE)
    for s in (-1, 1):
        rail = [(s * 0.79, y0, roof), (s * 0.80, 0.30, 1.645), (s * 0.965, 0.98, 1.355), (s * 1.00, 1.12, 1.08), (s * 1.00, 1.12, FLOOR)]
        out.add(bent(rail, PIPE, 0.12, 9), CAGE)
        rear = float(cabin_top(0.70, -1.72)) - 0.24
        out.add(tube([(s * 0.77, y0, roof - 0.02), (s * 0.70, -1.72, rear), (s * 0.70, -1.90, 1.12)], PIPE * 0.9, 8), CAGE)
        out.add(tube([(s * 0.985, y0, 0.66), (s * 1.00, 1.10, 1.02)], PIPE * 0.9, 8), CAGE)
        # Foot plates and gussets.
        for y in (y0, 1.12):
            out.add(rbox(0.13, 0.13, 0.02, 0.006).at(s * 1.00, y, FLOOR + 0.008), CAGE, rank=1)
        out.add(rbox(0.02, 0.09, 0.09, 0.005).turned(x=45).at(s * 0.80, y0 + 0.04, roof - 0.04), CAGE, rank=2)


def _dial(out, x, y, z, radius, needle, tilt=0.0):
    group = Group()
    group.add(pipe_ring(radius, radius * 0.82, 0.05, 0.008, 22), "BlackPlastic")
    group.add(can(radius * 0.85, 0.014, 0.002, 20), *WHITE)
    group.add(block(0.007, radius * 0.8, 0.004).at(0, radius * 0.25, 0.018).turned(z=needle), *RED, rank=2)
    for k in range(7):
        a = math.radians(-120 + 40 * k)
        group.add(block(0.006, 0.014, 0.002).at(0, radius * 0.66, 0.0155).turned(z=math.degrees(-a)), "BlackPlastic", rank=2)
    out.extend(mp.placed(group, (x, y, z), (0, -1, tilt)))


def dashboard(out):
    pad = [(-0.02, 0.0), (0.02, -0.04), (0.46, -0.06), (0.60, 0.02), (0.50, 0.075), (0.26, 0.10), (0.10, 0.105), (0.02, 0.07), (-0.02, 0.04)]
    line = [(x, 0.72 - 0.05 * x * x, 1.245) for x in np.linspace(1.14, -1.14, 11)]
    out.add(sweep(line, pad), CLOTH)
    lower = [(0.02, 0.0), (0.40, 0.0), (0.40, -0.24), (0.14, -0.24), (0.06, -0.18)]
    out.add(sweep(line, [(a, b - 0.02) for a, b in lower]), "BlackPlastic")
    # Binnacle with one large and two smaller dials, three pods on top, screen and switches in the middle.
    out.add(rbox(0.62, 0.20, 0.20, 0.06).at(-SEAT_X, 0.76, 1.285), CLOTH)
    _dial(out, -SEAT_X, 0.66, 1.275, 0.090, -40)
    for dx, needle in ((-0.185, 60), (0.185, 20)):
        _dial(out, -SEAT_X + dx, 0.66, 1.262, 0.062, needle)
    for k in range(3):
        out.add(can(0.062, 0.10, 0.015, 18).facing((0, 1, 0)).at(-0.09 + 0.135 * k, 0.735, 1.375), "BlackPlastic")
        _dial(out, -0.09 + 0.135 * k, 0.735, 1.375, 0.056, -50 + 45 * k)
    out.add(rbox(0.27, 0.02, 0.13, 0.008).at(0.045, 0.70, 1.175), "BlackPlastic", rank=1)
    out.add(rbox(0.23, 0.008, 0.09, 0.0).at(0.045, 0.688, 1.180), "EnergyGlow", rank=1)
    for k in range(5):
        out.add(can(0.010, 0.03, 0.002, 8).facing((0, -1, 0.5)).at(-0.045 + 0.045 * k, 0.70, 1.075), "BrushedSteel" if k else "ColorPlastic", None if k else RED[1], rank=2)


def controls(out):
    wheel = mp.steering_wheel(WHEEL["radius"], 3, (CLOTH, None), ("BrushedSteel", None), WHEEL["dish"])
    out.extend(mp.placed(wheel, WHEEL["hub"], WHEEL["direction"]))
    out.add(rbox(0.26, 1.80, 0.13, 0.04).at(0, 0.02, FLOOR + 0.05), CLOTH)
    out.add(lathe([(0.062, 0), (0.030, 0.07), (0.018, 0.09), (0, 0.09)], 14).at(0, 0.22, FLOOR + 0.115), CLOTH, rank=1)
    out.add(tube([(0, 0.22, FLOOR + 0.18), (0, 0.19, FLOOR + 0.36)], 0.013, 8), "BrushedSteel")
    out.add(ball(0.036, 14, 8).at(0, 0.188, FLOOR + 0.385), *WHITE)
    # Tall drift handbrake.
    out.add(tube([(0.09, 0.02, FLOOR + 0.10), (0.09, 0.05, FLOOR + 0.40)], [0.014, 0.020], 8), *RED)
    for x in (-0.38, -0.52, -0.66):
        out.add(rbox(0.075, 0.016, 0.085, 0.006).turned(x=-25).at(x, 0.92, FLOOR + 0.14), "BrushedSteel", rank=1)
    # Extinguisher in front of the passenger seat.
    out.add(can(0.058, 0.27, 0.03, 16).turned(y=90).at(0.38, 0.32, FLOOR + 0.075), *RED)
    out.add(can(0.022, 0.05, 0.005, 10).turned(y=90).at(0.65, 0.32, FLOOR + 0.075), "BlackPlastic", rank=1)
    out.add(rbox(0.26, 0.03, 0.07, 0.012).turned(x=-12).at(0, 0.42, 1.60), "BlackPlastic")
    out.add(rbox(0.23, 0.008, 0.05, 0.0).turned(x=-12).at(0, 0.404, 1.597), "Chrome", rank=1)


def bottles(out):
    """Two blue gas bottles with valves, strapped down on the luggage floor."""
    z = 1.255
    for x in (-0.25, 0.25):
        body = lathe([(0, 0), (0.09, 0.004), (0.128, 0.035), (0.132, 0.06), (0.132, 0.50), (0.118, 0.565), (0.060, 0.615), (0.045, 0.63), (0, 0.63)], 26)
        out.add(body.facing((0, 1, 0.10)).at(x, -1.98, z - 0.02), *BLUE)
        out.add(can(0.136, 0.10, 0.002, 26).at(0, 0, 0.25).facing((0, 1, 0.10)).at(x, -1.98, z - 0.02), *WHITE, rank=1)
        out.add(can(0.030, 0.07, 0.006, 12).at(0, 0, 0.63).facing((0, 1, 0.10)).at(x, -1.98, z - 0.02), "Brass")
        out.add(can(0.040, 0.025, 0.006, 10).at(0, 0, 0.70).facing((0, 1, 0.10)).at(x, -1.98, z - 0.02), "Chrome", rank=1)
        out.add(bent([(x, -1.31, z + 0.04), (x * 0.6, -1.28, z + 0.12), (0, -1.36, z + 0.16)], 0.012, 0.05, 6), "BrushedSteel", rank=1)
        for y in (-1.80, -1.48):
            a = np.linspace(-0.25, math.pi + 0.25, 11)
            band = np.column_stack([x + 0.139 * np.cos(a), np.full(11, y), z - 0.02 + (y + 1.98) * 0.1 + 0.139 * np.sin(a)])
            out.add(sweep(band, [(-0.018, -0.003), (0.018, -0.003), (0.018, 0.003), (-0.018, 0.003)], up=(0, 1, 0)), "BrushedSteel", rank=1)
    out.add(rbox(0.90, 0.62, 0.03, 0.01).at(0, -1.66, 1.125), "BrushedSteel", rank=1)


def build(out):
    for part in (seats, driver, cage, dashboard, controls, bottles):
        part(out)

