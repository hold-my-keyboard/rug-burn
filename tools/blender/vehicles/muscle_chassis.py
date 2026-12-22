# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Chassis pieces both muscle shells share: base plate edges, bulkheads, arms, struts, the marks of a toy.

Coordinates are those of the car. Moving parts get their origin from the `Node` they are put into.
"""

import math

import numpy as np

import muscle_mesh as mm
import muscle_parts as mp
from muscle_kit import Group, bent, can, dome, letters, pipe_ring, plate, rbox, sweep, tube

STEEL = "BrushedSteel"


def chord(arch, z):
    """Where a wheel opening starts and ends at height z: (y behind, y in front)."""
    y, centre, r = arch
    h = math.sqrt(r * r - (z - centre) ** 2)
    return y - h - 0.02, y + h + 0.02


def base_board(right, z, thickness):
    """A symmetrical cast plate; `right` runs along its right-hand edge from front to back."""
    ring = [tuple(p) for p in right] + [(-x, y) for x, y in reversed(right)]
    return plate(mm.outline(ring, 0.03, 0.4, 0.03), thickness, 0.014, under=True).at(0, 0, z)


def wall(side, top, y, bottom, gap=0.065, thickness=0.03):
    """A bulkhead across the car that fills the casting at y, from the floor to the sheet above."""
    zs = np.linspace(bottom, float(top(1.2, y)) - 0.10, 8)
    right = [(float(side(y, z)) - gap, z) for z in zs]
    xs = np.linspace(right[-1][0] - 0.05, 0.0, 7)
    half = right + [(x, float(top(x, y)) - gap) for x in xs]
    ring = half + [(-x, z) for x, z in reversed(half[:-1])]
    return plate(np.array(ring), thickness, 0.0).facing((0, 1, 0)).at(0, y, 0)


def toy_rivet(out, y, down, slot="ZincAlloy"):
    """One of the two rivets that hold a die-cast together."""
    out.add(pipe_ring(0.15, 0.10, 0.03, 0.01, 28).turned(x=180).at(0, y, down + 0.006), slot)
    out.add(dome(0.10, 0.045, 20, 3).turned(x=180).at(0, y, down + 0.002), STEEL)


def peg_hole(out, x, y, down, slot="ZincAlloy"):
    """The collar for the peg that holds the toy in its box."""
    out.add(pipe_ring(0.105, 0.062, 0.045, 0.012, 20).turned(x=180).at(x, y, down + 0.006), slot, rank=1)
    out.add(can(0.064, 0.006, 0.001, 16).turned(x=180).at(x, y, down + 0.004), "BlackPlastic", rank=1)


def parting_line(out, right, z, slot="ZincAlloy"):
    """The seam where the two halves of the mould met: a fine ridge around a plate made by `base_board`."""
    line = [(x, y, z) for x, y in right] + [(-x, y, z) for x, y in reversed(right)]
    # The ring runs clockwise, so outwards is to the left.
    out.add(sweep(line, [(0.004, 0.006), (-0.010, 0.0), (0.004, -0.006)], closed=True), slot, rank=2)


def floor_text(word, size, x, y, down, turn=0):
    """Raised letters on the underside, readable from below."""
    return letters(word, size, 0.022, bold=0.003).turned(z=turn).facing((0, 0, -1), (0, 1, 0)).at(x, y, down + 0.004)


def wishbone(out, wheel, s, inner, spread=0.24, color=("Gunmetal", None)):
    """Lower arm, upright, hub and tie rod of one wheel, s = -1 left, 1 right. `inner` is the x of the pivot."""
    y, z = wheel["pos"].y, wheel["pos"].z
    outer = abs(wheel["pos"].x) - 0.20
    for dy in (-spread, spread):
        line = [(s * inner, y + dy, z), (s * (inner + 0.18), y + dy * 0.9, z - 0.01), (s * outer, y, z - 0.10)]
        out.add(bent(line, 0.034, 0.08, 10), *color)
        out.add(can(0.046, 0.10, 0.01, 14).turned(x=90).at(s * inner, y + dy + 0.05, z), "BlackPlastic", rank=1)
    out.add(rbox(0.07, 0.12, 0.30, 0.02).at(s * outer, y, z), "ZincAlloy")
    out.add(can(0.075, 0.16, 0.012, 18).facing((s, 0, 0)).at(s * outer, y, z), "Gunmetal")
    out.add(tube([(s * (inner - 0.06), y - 0.17, z + 0.05), (s * outer, y - 0.12, z + 0.05)], 0.018, 8), STEEL, rank=1)


def strut(upper, lower, radius=0.078, color=("ColorPlastic", "#d8201a")):
    """A coilover between two points, in car coordinates relative to `upper`: (length, group)."""
    a, b = np.asarray(upper, float), np.asarray(lower, float)
    unit = mp.coilover(float(np.linalg.norm(b - a)), radius, color)
    turned = Group()
    turned.items = [(p.facing(a - b, (0, 1, 0)), slot, rank) for p, slot, rank in unit.items]
    return turned


def strut_node(name, upper, lower, radius=0.078, color=("ColorPlastic", "#d8201a")):
    """The node of a coilover: origin at its upper eye, `_End` at the lower one."""
    node = mm.Node(name, tuple(upper))
    node.parts.extend(strut(upper, lower, radius, color).moved(*upper))
    node.end = lower
    return node
