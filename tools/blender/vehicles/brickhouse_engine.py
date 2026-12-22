# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Under the hood of Brickhouse: a big V8 with a shaker scoop that sticks out through the hood."""

import math

import numpy as np

import muscle_mesh as mm
from brickhouse_shape import hood_top
from muscle_kit import TAU, Group, bent, block, bolt, can, donut, lathe, pipe_ring, plate, rbox, sweep, tube
from muscle_surface import Block, box_skin, rows, step

PAINT = ("ColorPlastic", "#e2761b")  # the engine maker's orange
RED = ("ColorPlastic", "#c4161c")
WIRE = ("ColorPlastic", "#f0c419")
CENTRE = 2.03  # y of the middle of the engine


def _bank(s):
    """One cylinder bank in its own axes: x out of the engine, y along, z away from the crank."""
    out = Group()
    out.add(rbox(0.30, 0.98, 0.17, 0.03).at(0, 0, 0.0), *PAINT)
    cover = rbox(0.215, 0.92, 0.13, 0.035).at(0, 0, 0.135)
    out.add(cover, "Chrome")
    out.add(rbox(0.25, 0.955, 0.022, 0.008).at(0, 0, 0.088), "Chrome", rank=1)
    for k in range(9):
        out.add(block(0.010, 0.68, 0.016).at(-0.064 + 0.016 * k, -0.01, 0.203), "Chrome", rank=2)
    for y in (-0.40, 0.40):
        for x in (-0.085, 0.085):
            out.add(bolt(0.013, 0.016).at(x, y, 0.194), "BrushedSteel", rank=2)
    cap_y = 0.405 if s > 0 else -0.405
    out.add(can(0.040, 0.045, 0.010, 18).at(0, cap_y, 0.195), "BlackPlastic", rank=1)
    for y in (-0.36, -0.12, 0.12, 0.36):
        # Exhaust flanges and spark plugs on the outside.
        out.add(rbox(0.03, 0.13, 0.09, 0.012).at(0.155, y, -0.02), "Gunmetal", rank=1)
        out.add(can(0.014, 0.05, 0.004, 8).facing((1, 0, 0.5)).at(0.15, y + 0.085, 0.045), *IVORY, rank=2)
    return out


IVORY = ("ColorPlastic", "#f1ead6")
TILT = 43


def _place_bank(group, s):
    out = Group()
    for p, slot, r in group.items:
        q = p.turned(y=TILT).at(0.315, CENTRE, 0.985)
        out.items.append((q if s > 0 else q.mirrored(), slot, r))
    return out


def block_and_heads(out):
    out.add(rbox(0.50, 1.00, 0.44, 0.05).at(0, CENTRE, 0.77), *PAINT)
    for s in (-1, 1):
        out.extend(_place_bank(_bank(s), s))
        out.add(rbox(0.12, 0.96, 0.36, 0.05).turned(y=s * 30).at(s * 0.235, CENTRE, 0.86), *PAINT)
    out.add(rbox(0.30, 0.90, 0.10, 0.03).at(0, CENTRE, 1.055), "ZincAlloy")
    for s in (-1, 1):
        for y in (-0.33, -0.11, 0.11, 0.33):
            out.add(bent([(s * 0.05, CENTRE + y * 0.55, 1.13), (s * 0.13, CENTRE + y * 0.9, 1.14), (s * 0.215, CENTRE + y, 1.06)], 0.034, 0.08, 7), "ZincAlloy", rank=1)
    out.add(rbox(0.22, 0.30, 0.11, 0.02).at(0, CENTRE, 1.155), "Brass")


def headers(out):
    """Four pipes a side, down to a collector."""
    for s in (-1, 1):
        for k, y in enumerate((-0.36, -0.12, 0.12, 0.36)):
            start = (s * 0.435, CENTRE + y, 0.875)
            out.add(bent([
                start, (s * 0.60, CENTRE + y, 0.80), (s * (0.62 - 0.012 * k), CENTRE + y - 0.10, 0.66),
                (s * (0.52 - 0.02 * (k % 2)), CENTRE - 0.42 + 0.03 * k, 0.60), (s * 0.40, CENTRE - 0.56, 0.60),
            ], 0.034, 0.09, 7), "BrushedSteel")
        out.add(can(0.075, 0.14, 0.012, 16).turned(x=90).at(s * 0.40, CENTRE - 0.50, 0.60), "BrushedSteel")


def front_drive(out):
    """Pulleys, belt, alternator, water pump."""
    y = CENTRE + 0.55
    wheels = [((0.0, 0.66), 0.115), ((0.0, 0.98), 0.095), ((0.34, 1.12), 0.062), ((-0.32, 1.06), 0.068)]
    for (x, z), r in wheels:
        disc = lathe([(0, 0), (r, 0), (r, 0.012), (r * 0.86, 0.022), (r, 0.034), (r, 0.046), (r * 0.7, 0.046), (r * 0.6, 0.03), (0, 0.03)], 22)
        out.add(disc.turned(x=-90).at(x, y, z), "BrushedSteel", rank=1)
        out.add(bolt(0.020, 0.018).turned(x=-90).at(x, y + 0.03, z), "Gunmetal", rank=2)
    for path in (((0.0, 0.66, 0.115), (0.34, 1.12, 0.062), (0.0, 0.98, 0.095)), ((0.0, 0.66, 0.115), (0.0, 0.98, 0.095), (-0.32, 1.06, 0.068))):
        loop = _belt(path)
        line = [(x, y + 0.023, z) for x, z in loop]
        out.add(sweep(line, [(-0.012, -0.008), (0.012, -0.008), (0.012, 0.008), (-0.012, 0.008)], up=(0, 1, 0), closed=True), "BlackPlastic")
    out.add(can(0.095, 0.17, 0.02, 22).turned(x=90).at(0.34, y - 0.012, 1.12), "ZincAlloy")
    for k in range(6):
        a = TAU * k / 6
        out.add(block(0.012, 0.012, 0.03).at(0.34 + 0.06 * math.cos(a), y - 0.004, 1.12 + 0.06 * math.sin(a)), "BlackPlastic", rank=2)
    out.add(can(0.085, 0.15, 0.02, 20).turned(x=90).at(-0.32, y - 0.012, 1.06), "Gunmetal")
    out.add(can(0.12, 0.10, 0.02, 20).turned(x=90).at(0, y - 0.01, 0.98), "ZincAlloy")
    out.add(rbox(0.05, 0.03, 0.30, 0.01).turned(y=25).at(0.20, y - 0.04, 1.02), "Gunmetal", rank=1)


def _belt(circles):
    """The outline of a tight belt around circles (x, z, r): their convex hull."""
    points = []
    for x, z, r in circles:
        points += [(x + r * math.cos(TAU * k / 14), z + r * math.sin(TAU * k / 14)) for k in range(14)]
    points = sorted(set(points))

    def half(ps):
        out = []
        for p in ps:
            while len(out) > 1 and (out[-1][0] - out[-2][0]) * (p[1] - out[-2][1]) - (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0]) <= 0:
                out.pop()
            out.append(p)
        return out[:-1]

    ring = np.array(half(points) + half(points[::-1]))
    return mm.outline(ring, 0.0, 0.2)


def fan(out):
    """Six blades and a hub around the origin, turning around Y."""
    for k in range(6):
        blade = plate(mm.outline([(0.04, -0.035), (0.29, -0.062), (0.30, 0.05), (0.04, 0.03)], 0.012, 1.0, 0.02), 0.012, 0.004)
        out.add(blade.at(0, 0, -0.006).turned(x=24).turned(z=60 * k).facing((0, 1, 0)), "BlackPlastic")
    out.add(can(0.06, 0.05, 0.010, 18).at(0, 0, -0.025).facing((0, 1, 0)), "BrushedSteel")
    out.add(bolt(0.022, 0.02).at(0, 0, 0.024).facing((0, 1, 0)), "Chrome", rank=1)


def cooling(out):
    """Radiator with core, tanks and cap, shroud and hoses."""
    y = 2.905
    out.add(rbox(1.22, 0.05, 0.50, 0.008).at(0, y, 0.905), "BlackPlastic")
    for k in range(17):
        out.add(block(0.016, 0.064, 0.46).at(-0.576 + 0.072 * k, y, 0.905), "BrushedSteel", rank=2)
    out.add(rbox(1.26, 0.095, 0.085, 0.022).at(0, y, 1.185), "Brass")
    out.add(rbox(1.26, 0.095, 0.075, 0.022).at(0, y, 0.625), "Brass", rank=1)
    out.add(can(0.050, 0.022, 0.008, 18).at(0.42, y, 1.224), "Chrome", rank=1)
    out.add(rbox(0.09, 0.022, 0.012, 0.004).at(0.42, y, 1.250), "Chrome", rank=2)
    shroud = pipe_ring(0.335, 0.315, 0.10, 0.008, 32).facing((0, -1, 0)).at(0, y - 0.02, 0.93)
    out.add(shroud, "BlackPlastic")
    out.add(bent([(0.24, y - 0.03, 1.195), (0.24, y - 0.18, 1.20), (0.07, y - 0.30, 1.145), (0.03, CENTRE + 0.44, 1.10)], 0.040, 0.09, 12), "BlackPlastic")
    for p in ((0.24, y - 0.055, 1.195), (0.035, CENTRE + 0.47, 1.11)):
        out.add(donut(0.040, 0.008, 16, 6).facing((0, 1, 0)).at(*p), "Chrome", rank=2)
    out.add(bent([(-0.30, y - 0.03, 0.66), (-0.30, y - 0.16, 0.66), (-0.16, CENTRE + 0.50, 0.90)], 0.040, 0.08, 12), "BlackPlastic", rank=1)


def ignition(out):
    """Distributor at the back with eight plug leads, coil on the firewall."""
    x0, y0, z0 = 0.0, CENTRE - 0.44, 1.10
    out.add(can(0.052, 0.10, 0.008, 18).at(x0, y0, z0), "ZincAlloy")
    out.add(can(0.066, 0.075, 0.014, 18).at(x0, y0, z0 + 0.09), *RED)
    for s in (-1, 1):
        for k, y in enumerate((-0.36, -0.12, 0.12, 0.36)):
            a = math.radians(25 + 40 * k)
            tower = np.array([x0 + s * 0.045 * math.sin(a), y0 + 0.045 * math.cos(a), z0 + 0.16])
            plug = np.array([s * 0.475, CENTRE + y + 0.085, 0.995])
            out.add(can(0.012, 0.03, 0.003, 8).at(*(tower - [0, 0, 0.006])), *RED, rank=2)
            mid = np.array([s * 0.12, CENTRE + y - 0.02 * k, 1.235 + 0.008 * k])
            out.add(bent([tower + [0, 0, 0.02], tower + [s * 0.03, 0.02, 0.07], mid, [s * 0.455, plug[1], 1.185], plug], 0.0095, 0.06, 5), *WIRE, rank=1)
    out.add(can(0.042, 0.16, 0.010, 16).at(0.22, 1.18, 1.08), "BlackPlastic", rank=1)
    out.add(tube([(0.22, 1.18, 1.25), (0.14, 1.32, 1.31), (0.0, y0, z0 + 0.19)], 0.010, 6), *WIRE, rank=2)


def ancillaries(out):
    """Battery, bottles, brake booster, inner structure."""
    # Battery with caps and cables.
    bx, by, bz = 0.56, 2.70, 0.98
    out.add(rbox(0.27, 0.21, 0.24, 0.018).at(bx, by, bz), "BlackPlastic")
    out.add(rbox(0.255, 0.195, 0.03, 0.01).at(bx, by, bz + 0.125), *RED)
    for k in range(4):
        out.add(can(0.017, 0.014, 0.004, 10).at(bx - 0.075 + 0.05 * k, by + 0.03, bz + 0.138), "BlackPlastic", rank=2)
    for dx, slot in ((-0.09, RED), (0.09, ("BlackPlastic", None))):
        out.add(can(0.017, 0.03, 0.004, 10).at(bx + dx, by - 0.06, bz + 0.136), "ZincAlloy", rank=2)
        out.add(bent([(bx + dx, by - 0.06, bz + 0.165), (bx + dx * 1.3, by - 0.16, bz + 0.17), (bx + 0.10, by - 0.28, bz - 0.05)], 0.013, 0.06, 6), *slot, rank=1)
    out.add(rbox(0.32, 0.26, 0.03, 0.01).at(bx, by, bz - 0.135), "Gunmetal", rank=1)
    # Washer bottle.
    out.add(rbox(0.20, 0.24, 0.26, 0.04, 2).at(-0.58, 2.70, 1.0), "ColorPlastic", "#dfe7ea")
    out.add(can(0.040, 0.03, 0.008, 16).at(-0.58, 2.70, 1.128), "ColorPlastic", "#2b62b5", rank=1)
    out.add(tube([(-0.52, 2.62, 1.12), (-0.62, 2.30, 1.29), (-0.55, 1.30, 1.31)], 0.010, 6), "BlackPlastic", rank=2)
    # Brake booster and master cylinder.
    booster = lathe([(0, 0), (0.10, 0), (0.145, 0.03), (0.15, 0.06), (0.14, 0.085), (0.09, 0.115), (0.03, 0.12), (0, 0.12)], 28)
    out.add(booster.facing((0, 1, 0)).at(-0.55, 1.13, 1.10), "Gunmetal")
    out.add(rbox(0.085, 0.20, 0.08, 0.02).at(-0.55, 1.32, 1.10), "ZincAlloy")
    out.add(rbox(0.10, 0.17, 0.06, 0.02).at(-0.55, 1.33, 1.17), "ColorPlastic", "#e9e4cf", rank=1)
    out.add(rbox(0.20, 0.06, 0.09, 0.02).at(0.52, 1.16, 1.14), "BlackPlastic", rank=1)
    out.add(can(0.045, 0.12, 0.012, 16).facing((0, 1, 0)).at(0.52, 1.17, 1.14), "ZincAlloy", rank=1)
    # Strut towers and brace.
    for s in (-1, 1):
        out.add(can(0.135, 0.05, 0.014, 22).at(s * 0.62, 2.27, 1.215), "Gunmetal")
        out.add(can(0.05, 0.03, 0.008, 14).at(s * 0.62, 2.27, 1.262), "Chrome", rank=1)
        for k in range(3):
            a = TAU * k / 3 + 0.5
            out.add(bolt(0.014, 0.016).at(s * 0.62 + 0.095 * math.cos(a), 2.27 + 0.095 * math.sin(a), 1.262), "BrushedSteel", rank=2)
        out.add(bent([(s * 0.62, 2.20, 1.27), (s * 0.60, 1.60, 1.30), (s * 0.46, 1.14, 1.30)], 0.022, 0.1, 8), "Gunmetal", rank=1)


# ---------------------------------------------------------------------------------------------
# The scoop


def _scoop_side(y, z):
    return 0.292 - 0.09 * (z - 1.40) - 0.02 * step(y - 2.0, 0.6)


def _scoop_top(x, y):
    return 1.552 + 0.135 * step(y - 1.92, 0.42) - 0.35 * x**2


scoop_form = Block(
    _scoop_side, _scoop_top, lambda x, y: 0 * x + 1.33, lambda x, z: 2.355 + 0.17 * (z - 1.40) - 0.35 * x**2,
    lambda x, z: 1.575 + 0.55 * (z - 1.40), {"side": 0.055, "top": 0.055, "bottom": 0.01, "nose": 0.03, "tail": 0.07},
)


def scoop():
    """The shaker: painted housing, open at the front. Returns the mesh object."""
    edge = [0.016, 0.045]
    points, quads = box_skin(scoop_form, rows(0.29, 0.12, (), edge), rows(0.8, 0.13, edge, edge), rows(0.3, 0.12, (), edge))
    obj = mm.mesh_object("Scoop", points, quads, ["TrimPaint"])
    cuts = []
    for s in (-1, 1):
        mouth = mm.outline([(s * 0.028, 1.515), (s * 0.225, 1.515), (s * 0.215, 1.632), (s * 0.028, 1.645)][:: s], 0.022, 0.05, 0.012)
        cuts.append(mm.hole_cutter(mm.Edge(scoop_form, mouth, "front"), 2.10, 3.4, bevel=0.012, slot="TrimPaint"))
    # The MANIFOLD solver refuses this small housing, EXACT takes it.
    return mm.boolean(obj, cuts, solver="EXACT")


def scoop_details(out):
    for s in (-1, 1):
        out.add(rbox(0.185, 0.012, 0.125, 0.004).at(s * 0.125, 2.135, 1.575), "BlackPlastic")
        for k in range(5):
            out.add(block(0.007, 0.02, 0.12).at(s * (0.055 + 0.035 * k), 2.31, 1.577), "Chrome", rank=2)
        for z in (1.545, 1.605):
            out.add(block(0.18, 0.02, 0.007).at(s * 0.125, 2.312, z), "Chrome", rank=2)
    # Rubber skirt between scoop and hood, round air cleaner below.
    ring = mm.outline([(-0.305, 1.545), (0.305, 1.545), (0.278, 2.435), (-0.278, 2.435)], [0.08, 0.08, 0.11, 0.11], 0.08)
    z = np.array([float(hood_top(abs(x), y)) for x, y in ring]) - 0.055
    out.add(sweep(np.column_stack([ring, z]), [(-0.02, -0.03), (0.02, -0.03), (0.024, 0.02), (-0.024, 0.02)], closed=True), "BlackPlastic")
    out.add(plate(mm.grown(ring, -0.01), 0.03, 0.008).at(0, 0, 1.345), "BlackPlastic")
    out.add(can(0.27, 0.115, 0.02, 28).at(0, CENTRE, 1.225), "Chrome")
    out.add(donut(0.271, 0.008, 28, 4).at(0, CENTRE, 1.285), "BlackPlastic", rank=2)


def build(out):
    for part in (block_and_heads, headers, front_drive, cooling, ignition, ancillaries, scoop_details):
        part(out)

