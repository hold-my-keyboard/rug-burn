# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Small hardware both buggies are full of: bolts, rivets, rod ends, coil-over shocks, hoses, clamps."""

import math

import numpy as np

from . import curves
from .curves import TAU, unit
from .mesher import axis_matrix, detail


def bolt(m, at, axis, size=0.07, slot="BrushedSteel", height=0.55, washer=True, color=None):
    """A hex head lying on a surface. `size` is the width across the flats, `axis` points away from the surface."""
    d = detail()
    if not d.bolts:
        return
    r = size / math.sqrt(3)
    lift = 0.0
    if washer and d.bolts > 1:
        lift = size * 0.14
        m.lathe([(size * 0.72, -0.01), (size * 0.72, lift)], at, axis, slot, color, sides=9)
    top = lift + size * height
    profile = [(r, lift - 0.012), (r, top - size * 0.1), (r * 0.8, top)] if d.bolts > 1 else [(r, -0.012), (r, top)]
    m.lathe(profile, at, axis, slot, color, sides=6, angle=20)


def socket_screw(m, at, axis, size=0.06, slot="Gunmetal", color=None):
    """A round head with a hexagon hole in it."""
    d = detail()
    if not d.bolts:
        return
    r, top = size / 2, size * 0.7
    if d.bolts < 2:
        m.lathe([(r, -0.012), (r, top)], at, axis, slot, color, sides=8)
        return
    m.lathe([(0, -0.012), (r, -0.012), (r, top * 0.82), (r * 0.86, top), (r * 0.56, top), (r * 0.5, top * 0.45), (0, top * 0.45)], at, axis, slot, color, sides=12)


def rivet(m, at, axis, radius=0.035, slot="ZincAlloy", color=None, low=0.55):
    """A domed rivet head."""
    d = detail()
    if not d.bolts:
        return
    steps = (0.0, 0.5, 0.85, 1.0) if d.bolts > 1 else (0.0, 1.0)
    dome = [(radius * math.cos(s * math.pi / 2), radius * low * math.sin(s * math.pi / 2)) for s in steps]
    m.lathe([(radius, -0.01), *dome], at, axis, slot, color, sides=10 if d.bolts > 1 else 6, angle=70)


def cross_screw(m, at, axis, radius=0.045, slot="BrushedSteel", color=None):
    """A pan-head screw with a cross recess."""
    d = detail()
    if not d.bolts:
        return
    if d.bolts < 2:
        rivet(m, at, axis, radius, slot, color)
        return
    base = axis_matrix(at, axis)
    a, b = radius * 0.62, radius * 0.17
    cross = [(a, -b), (a, b), (b, b), (b, a), (-b, a), (-b, b), (-a, b), (-a, -b), (-b, -b), (-b, -a), (b, -a), (b, -b)]
    lift = np.eye(4)
    lift[2, 3] = radius * 0.3
    m.plate(curves.circle(radius, 14), radius * 0.6, base @ lift, slot, color, holes=[cross], edge=radius * 0.1)
    m.lathe([(radius * 0.8, -0.01), (radius * 0.8, radius * 0.12)], at, axis, "InteriorDark", sides=8)


def rod_end(m, at, axis, shank, size=0.075, slot="BrushedSteel", ball="Chrome"):
    """A rod end joint: a ring around a ball, with a bolt through it along `axis` and a shank along `shank`."""
    d = detail()
    at, axis, shank = np.asarray(at, dtype=float), unit(axis), unit(shank)
    half = size * 0.42
    if d.level < 2:
        m.lathe([(size * 0.62, -half * 0.7), (size * 0.9, -half), (size, -half * 0.5), (size, half * 0.5), (size * 0.9, half), (size * 0.62, half * 0.7)],
                at, axis, slot, closed=True)
        m.lathe([(size * 0.3, -size * 0.62), (size * 0.42, -size * 0.5), (size * 0.66, 0), (size * 0.42, size * 0.5), (size * 0.3, size * 0.62)],
                at, axis, ball)
    else:
        m.lathe([(size, -half), (size, half)], at, axis, slot)
    m.rod(at + shank * size * 0.8, at + shank * size * 2.1, size * 0.46, slot, sides=6 if d.level else None)


def clamp(m, at, axis, radius, width=0.045, slot="BrushedSteel"):
    """A hose clamp with its screw housing."""
    d = detail()
    if not d.trinkets:
        return
    m.lathe([(radius * 0.96, -width / 2), (radius + 0.012, -width / 2), (radius + 0.012, width / 2), (radius * 0.96, width / 2)], at, axis, slot, closed=True)
    if d.bolts > 1:
        base = axis_matrix(at, axis)
        side = base[:3, 0]
        m.box((0.05, 0.035, width * 0.9), (radius + 0.022, 0, 0), slot, round=0.01, m=base)
        m.rod(np.asarray(at) + side * (radius + 0.03) - base[:3, 1] * 0.05, np.asarray(at) + side * (radius + 0.03) + base[:3, 1] * 0.045, 0.012, slot)


def hose(m, points, radius, slot="BlackPlastic", color=None, per_segment=7, ends=(None, None)):
    """A soft line through points: hoses, cables, belts of wire."""
    d = detail()
    if not d.trinkets:
        return
    path = curves.smooth(points, max(2, per_segment // (1, 2, 4, 6)[d.level]))
    m.pipe(path, radius, slot, color, ends=tuple(e or "flat" for e in ends))


def coil_over(m, top, bottom, spring, body=0.05, coil=0.085, wire=0.019, turns=6.5, reservoir=None, axis=(0, 1, 0), slot="ZincAlloy",
              seat=("BlackPlastic", None)):
    """A coil-over damper from the upper to the lower eye. `spring` is (slot, colour); `axis` the bolts of the eyes;
    `reservoir` a direction in which an extra oil tank hangs on the body."""
    d = detail()
    top, bottom = np.asarray(top, dtype=float), np.asarray(bottom, dtype=float)
    down = unit(bottom - top)
    length = float(np.linalg.norm(bottom - top))

    def at(share, off=0.0):
        return top + down * (length * share + off)

    eye = body * 0.95
    for end in (top, bottom):
        if d.level < 2:
            m.lathe([(eye * 0.5, -0.045), (eye, -0.045), (eye, 0.045), (eye * 0.5, 0.045)], end, axis, "BrushedSteel", closed=True)
            m.rod(end - unit(axis) * 0.06, end + unit(axis) * 0.06, eye * 0.52, "BlackPlastic")
    # Damper body with a threaded sleeve, then the polished rod.
    split = 0.58
    m.lathe([(body * 0.75, 0.0), (body * 1.15, 0.015), (body * 1.15, 0.05), (body, 0.06), (body, length * split - 0.02), (body * 0.8, length * split)],
            at(0, eye * 0.7), down, slot)
    if d.level == 0:
        threads = [(body * (1.09 if k % 2 else 1.0), 0.019 * k) for k in range(8)]
        m.lathe(threads, at(0.12), down, slot, angle=80, sides=10)
    m.rod(at(split), at(1, -eye * 0.6), body * 0.42, "Chrome")
    # Seats: a nut above, a cup below.
    m.lathe([(body * 1.02, 0), (coil * 0.95, 0), (coil + wire * 1.3, 0.012), (coil + wire * 1.3, 0.036), (body * 1.02, 0.036)], at(0.14), down, *seat, sides=(10 if d.level == 0 else None), closed=True)
    m.lathe([(0, 0), (coil + wire * 1.3, 0), (coil + wire * 1.3, 0.024), (coil * 0.8, 0.036), (body * 0.7, 0.075), (0, 0.075)], at(1, -eye - 0.075), down, *seat)
    m.spring(at(0.14, 0.036 + wire * 0.8), at(1, -eye - 0.075 - wire * 0.8), coil, wire, turns, *spring)
    if reservoir is not None and d.trinkets:
        side = np.asarray(reservoir, dtype=float)
        side = unit(side - down * (side @ down))
        off = side * (body + body * 1.25)
        a, b = at(0.02) + off, at(0.02, length * 0.42) + off
        m.lathe([(body * 0.6, 0), (body * 0.8, 0.012), (body * 0.8, length * 0.42 - 0.012), (body * 0.6, length * 0.42)], a, b - a, slot)
        for share in (0.2, 0.75):
            m.lathe([(body * 0.78, -0.012), (body * 0.92, -0.012), (body * 0.92, 0.012), (body * 0.78, 0.012)], a + (b - a) * share, down, "BlackPlastic", closed=True)
        hose(m, [at(0.0, 0.03) + side * body * 0.6, at(-0.03) + off * 0.55, a - down * 0.03, a + down * 0.03], body * 0.22, "BlackPlastic")


def fins(m, start, end, count, outline, thickness, slot="ZincAlloy", color=None, up=None, holes=()):
    """Cooling fins: a flat outline repeated between two points."""
    d = detail()
    count = count if d.level == 0 else max(2, count // (1, 2, 3, 5)[d.level])
    start, end = np.asarray(start, dtype=float), np.asarray(end, dtype=float)
    base = axis_matrix(start, end - start, up)
    for k in range(count):
        step = base.copy()
        step[:3, 3] = start + (end - start) * (k / (count - 1))
        m.plate(outline, thickness, step, slot, color, holes=holes, edge=0)


def knurl(radius, teeth, depth):
    """The outline of a knob or a cog, as a flat loop."""
    n = teeth * 4
    angle = TAU * np.arange(n) / n
    r = radius - depth * (np.arange(n) % 4 >= 2)
    return np.stack([r * np.cos(angle), r * np.sin(angle)], 1)


def lamp(m, at, axis, opening, lens, depth, slot="HeadlightLens", facets=16):
    """The inside of a lamp: a deep reflector of flat facets with a glass dome at its bottom.

    `at` is the middle of the opening, `opening` and `lens` are radii. The housing around it is up to the caller and
    has to be hollow to `depth` + 0.03.
    """
    d = detail()
    at, axis = np.asarray(at, dtype=float), unit(axis)
    rings = (5, 3, 2, 1)[d.level]
    # A parabola from the glass to the rim; every facet catches the light on its own.
    bowl = [(lens + (opening - lens) * math.sqrt(t), -depth * (1 - t)) for t in np.linspace(0, 1, rings + 1)]
    back = [(opening + 0.012, 0.0), (lens + 0.012, -depth - 0.016), (lens * 0.5, -depth - 0.016), (lens * 0.5, -depth)]
    m.lathe([*bowl, *back], at, axis, "Chrome", closed=True, sides=(facets, 12, 8, 6)[d.level], angle=6 if d.level < 2 else 60)
    round_ = (22, 12, 8, 6)[d.level]
    low = -depth - 0.006
    dome = [(lens * math.cos(a), low + 0.012 + lens * 0.55 * math.sin(a)) for a in np.linspace(0, math.pi / 2, (6, 4, 3, 2)[d.level])]
    m.lathe([(lens, low), *dome], at, axis, slot, sides=round_, angle=70)
    if d.level < 2:
        m.lathe([(lens * 0.98, low), (lens * 1.16, low), (lens * 1.16, low + 0.022), (lens * 1.04, low + 0.028), (lens * 0.98, low + 0.022)], at, axis, "Gunmetal", closed=True, sides=round_, angle=60)


def tail_lens(m, at, axis, radius, slot="TaillightLens"):
    """A moulded lens with two steps and a dome, so that it has something to catch the light with."""
    d = detail()
    r = radius
    if d.level > 1:
        m.lathe([(r, -0.006), (r, 0.006), (r * 0.5, 0.02)], at, axis, slot, sides=(0, 0, 8, 6)[d.level])
        return
    steps = [(r, -0.008), (r, 0.006), (r * 0.86, 0.014), (r * 0.80, 0.006), (r * 0.66, 0.008), (r * 0.60, 0.019), (r * 0.50, 0.012), (r * 0.40, 0.014)]
    steps += [(r * 0.40 * math.cos(a), 0.014 + r * 0.22 * math.sin(a)) for a in np.linspace(0.3, math.pi / 2, 4)]
    m.lathe(steps, at, axis, slot, sides=22 if d.level == 0 else 12, angle=35)
