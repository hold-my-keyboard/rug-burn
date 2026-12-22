# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The cabin of Brickhouse: buckets in front, a bench behind, a wide dashboard with round dials."""

import math

import numpy as np

import muscle_mesh as mm
import muscle_parts as mp
from brickhouse_shape import BROWN, SADDLE, VINYL, cabin, side
from muscle_kit import Group, Piece, ball, bent, block, can, outward, pipe_ring, plate, rbox, rivet, sweep, tube

FLOOR = 0.575
SEAT_X, SEAT_Y = 0.53, -0.16
SUNK = 0.08  # the seats stand this deep in the floor, which makes room for a taller driver
WHEEL = dict(hub=(-SEAT_X, 0.36, 1.22), direction=(0, -1, 0.42), radius=0.265, dish=0.055)
LEATHER = "InteriorDark"
IVORY = ("ColorPlastic", "#f1ead6")


def _scaled(group, s):
    out = Group()
    out.items = [(p.scaled(s), slot, r) for p, slot, r in group.items]
    return out


def seats(out):
    front = _scaled(mp.bucket_seat(VINYL, BROWN), 1.36)
    for x in (-SEAT_X, SEAT_X):
        out.extend(front.moved(x, SEAT_Y, FLOOR - SUNK))
    out.add(mp.cushion(1.74, 0.46, 0.20, 0.07, 0.02).at(0, -1.08, FLOOR + 0.16), *VINYL)
    back = mp.cushion(1.74, 0.62, 0.16, 0.06, 0.02)
    out.add(back.turned(x=108).at(0, -1.33, FLOOR + 0.52), *VINYL)
    for x in (-0.43, 0.43):
        out.add(mp.cushion(0.46, 0.40, 0.05, 0.02, 0.012).at(x, -1.06, FLOOR + 0.262), *BROWN, rank=1)
        out.add(mp.cushion(0.46, 0.42, 0.05, 0.02, 0.012).turned(x=108).at(x, -1.262, FLOOR + 0.545), *BROWN, rank=1)


def dashboard(out):
    """A padded roll across the car with a bright strip, dials for the driver and a radio in the middle."""
    pad = [
        (-0.02, 0.0), (0.02, -0.03), (0.40, -0.05), (0.42, 0.02), (0.36, 0.10), (0.24, 0.12), (0.10, 0.12), (0.03, 0.09), (-0.02, 0.05),
    ]
    xs = np.linspace(1.13, -1.13, 13)
    line = [(x, 0.66 - 0.05 * x * x, 1.31) for x in xs]
    out.add(sweep(line, pad), LEATHER)
    lower = [(0.0, 0.0), (0.36, 0.0), (0.36, -0.22), (0.10, -0.22), (0.05, -0.18)]
    out.add(sweep(line, [(a, b - 0.025) for a, b in lower]), "BlackPlastic")
    strip = [(-0.015, -0.115), (0.005, -0.115), (0.005, -0.03), (-0.015, -0.03)]
    out.add(sweep(line, [(a - 0.012, b - 0.02) for a, b in strip]), "BrushedSteel")
    face_y = 0.60
    for x in (-0.66, -0.40):
        z = 1.265
        dial = Group()
        dial.add(pipe_ring(0.105, 0.088, 0.045, 0.01, 28), "Chrome")
        dial.add(can(0.09, 0.02, 0.004, 24), "BlackPlastic")
        dial.add(block(0.010, 0.075, 0.004).turned(z=-38 if x < -0.5 else 30).at(0.018 if x < -0.5 else -0.016, 0.022, 0.026), "ColorPlastic", "#ff5a1f", rank=2)
        for k in range(9):
            a = math.radians(-130 + 32.5 * k)
            dial.add(block(0.006, 0.018, 0.003).at(0, 0.070, 0.0225).turned(z=math.degrees(-a)), *IVORY, rank=2)
        out.extend(mp.placed(dial, (x, face_y, z), (0, -1, 0)))
    for k, x in enumerate((-0.16, 0.0, 0.16)):
        small = Group()
        small.add(pipe_ring(0.052, 0.042, 0.03, 0.006, 20), "Chrome", rank=1)
        small.add(can(0.043, 0.012, 0.003, 18), "BlackPlastic", rank=1)
        small.add(block(0.006, 0.034, 0.003).turned(z=-30 + 30 * k).at(0, 0.008, 0.013), *IVORY, rank=2)
        out.extend(mp.placed(small, (x, face_y + 0.035, 1.275), (0, -1, 0)))
    out.add(rbox(0.34, 0.03, 0.10, 0.012).at(0, 0.62, 1.14), "BlackPlastic", rank=1)
    for x in (-0.13, 0.13):
        out.add(can(0.022, 0.035, 0.006, 14).facing((0, -1, 0)).at(x, 0.605, 1.14), "Chrome", rank=2)
    out.add(rbox(0.17, 0.012, 0.035, 0.004).at(0, 0.604, 1.15), *IVORY, rank=2)
    out.add(rbox(0.46, 0.02, 0.12, 0.012).at(0.58, 0.61, 1.17), LEATHER, rank=1)
    out.add(can(0.016, 0.02, 0.004, 12).facing((0, -1, 0)).at(0.58, 0.602, 1.205), "Chrome", rank=2)


def driver(out):
    """Blue overalls, because the seats behind are pale."""
    heels = [(-SEAT_X - 0.13, 0.80, FLOOR + 0.02), (-SEAT_X + 0.13, 0.80, FLOOR + 0.02)]
    hip = (-SEAT_X, SEAT_Y - 0.07, 0.75)
    out.extend(mp.driver_at(hip, heels=heels, size=0.80, suit="ColorPlastic#3566b0", stripe="ColorPlastic#a63a24", **WHEEL))


def controls(out):
    wheel = mp.steering_wheel(WHEEL["radius"], 3, ("OakVarnish", None), ("Chrome", None), WHEEL["dish"])
    out.extend(mp.placed(wheel, WHEEL["hub"], WHEEL["direction"]))
    out.add(rbox(0.30, 1.72, 0.13, 0.04).at(0, -0.10, FLOOR + 0.045), LEATHER)
    out.add(rbox(0.20, 0.42, 0.03, 0.01).at(0, 0.10, FLOOR + 0.115), "BrushedSteel", rank=1)
    out.add(bent([(0, 0.12, FLOOR + 0.12), (0, 0.10, FLOOR + 0.30), (-0.03, 0.00, FLOOR + 0.42)], 0.013, 0.08, 8), "Chrome")
    out.add(ball(0.042, 14, 8).at(-0.03, -0.005, FLOOR + 0.44), *IVORY)
    for x, w in ((-0.36, 0.07), (-0.54, 0.10), (-0.70, 0.07)):
        out.add(rbox(w, 0.022, 0.09, 0.008).turned(x=-25).at(x, 0.83, FLOOR + 0.13), "BlackPlastic", rank=1)
    # Mirror with a pair of dice.
    out.add(rbox(0.30, 0.035, 0.085, 0.016).turned(x=-12).at(0, 0.225, 1.765), "BlackPlastic")
    out.add(rbox(0.27, 0.008, 0.062, 0.003).turned(x=-12).at(0, 0.206, 1.762), "Chrome", rank=1)
    out.add(tube([(0, 0.25, 1.78), (0, 0.285, 1.845)], 0.012, 6), "BlackPlastic", rank=1)
    for x, z, turn in ((-0.05, 1.60, 20), (0.045, 1.565, -30)):
        out.add(tube([(0, 0.235, 1.75), (x, 0.235, z + 0.03)], 0.004, 4), *IVORY, rank=2)
        out.add(rbox(0.072, 0.072, 0.072, 0.014).turned(20, 12, turn).at(x, 0.235, z), *IVORY, rank=1)
        out.add(rivet(0.010, 0.004, 6).facing((0, 1, 0)).turned(20, 12, turn).at(x, 0.273, z), "BlackPlastic", rank=2)


def trim(out):
    """Side panels behind the doors, kick panels, seat belts."""
    for s in (-1, 1):
        board = mm.outline([(-0.86, 1.38), (-0.84, 0.60), (-1.36, 0.60), (-1.36, 1.44), (-1.10, 1.44)], 0.04, 0.25)
        flat = plate(board, 0.03, 0.008)
        v = flat.v
        x = np.array([min(float(side(y, z)) - 0.10, 1.26) for y, z in v[:, :2]]) - v[:, 2]
        out.add(outward(Piece(np.column_stack([s * x, v[:, 0], v[:, 1]]), flat.f)), *SADDLE)
        anchor = (s * (float(cabin.side(-0.86, 1.60)) - 0.09), -0.86, 1.62)
        out.add(can(0.024, 0.012, 0.003, 12).facing((-s, 0, 0)).at(*anchor), "Chrome", rank=2)
        belt = [(anchor[0], -0.86, 1.61), (s * 0.90, -0.74, 1.30), (s * 0.86, -0.66, 0.80)]
        out.add(sweep(belt, [(-0.028, -0.004), (0.028, -0.004), (0.028, 0.004), (-0.028, 0.004)], up=(s, 0, 0.2)), "BlackPlastic", rank=2)


def build(out):
    seats(out)
    driver(out)
    dashboard(out)
    controls(out)
    trim(out)

