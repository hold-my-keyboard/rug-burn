# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Suspension pieces both buggies use, and the bookkeeping that gives every corner of the car its nodes.

Everything is described for the right side and mirrored for the left. How the game moves the nodes:
`Arm_*` swings around its origin so that `Arm_*_End` (or the wheel centre) rises with the wheel, `Link_*` and
`Shock_*` are aimed at their own `_End`, `Shaft_*` too and it spins, `Hub_*` rises with the wheel without steering.
"""

import numpy as np

from . import curves as C
from . import hardware as H
from .mesher import axis_matrix, detail

MIRROR = np.diag([-1.0, 1.0, 1.0, 1.0])


def flipped(point):
    return np.asarray(point, dtype=float) * (-1, 1, 1)


def corner(car, name, builder, origin, end=None, strut=False):
    """Adds the node `<name>` for both sides. `name` has an R where the left side has an L, for example "Arm_F%s".
    A `strut` gets a frame with the lower end straight below the origin, so that stretching it is exact."""
    for side in "RL":
        a = np.asarray(origin, dtype=float) if side == "R" else flipped(origin)
        b = None if end is None else np.asarray(end, dtype=float) if side == "R" else flipped(end)
        frame = axis_matrix(a, a - b, up=(0, 1, 0)) if strut else a

        def build(m, side=side):
            builder(m)
            if side == "L":
                m.move(0, MIRROR)

        node = name % side
        car.add(node, build, frame)
        if b is not None:
            car.end(f"{node}_End", node, b)


def wishbone(m, front, back, tip, radius, slot="BrushedSteel", bar=0.42, plate=0.0, color=None):
    """Two tubes from the pivots on the frame to a ball joint, a cross bar, and a gusset plate near the tip."""
    front, back, tip = (np.asarray(p, dtype=float) for p in (front, back, tip))
    d = detail()
    for foot in (front, back):
        way = C.unit(tip - foot)
        m.tube([foot + way * 0.03, tip - way * 0.04], radius, slot, color, ends=(None, None))
        if d.level < 2:
            m.rod(foot - (0, 0.052, 0), foot + (0, 0.052, 0), radius * 1.35, slot, color, edge=0.008)
            m.rod(foot - (0, 0.06, 0), foot + (0, 0.06, 0), radius * 0.75, "BlackPlastic")
    if bar:
        a, b = front + (tip - front) * bar, back + (tip - back) * bar
        m.rod(a, b, radius * 0.8, slot, color)
    if plate and d.trinkets:
        a, b = front + (tip - front) * (1 - plate), back + (tip - back) * (1 - plate)
        middle = (a + b + tip) / 3
        x, y = C.unit(tip - (a + b) / 2), C.unit(a - b)
        base = np.eye(4)
        base[:3, 0], base[:3, 1], base[:3, 2], base[:3, 3] = x, y, np.cross(x, y), middle
        flat = [((p - middle) @ x, (p - middle) @ y) for p in (a, b, tip)]
        hole = [C.circle(float(np.linalg.norm(a - b)) * 0.16, 14, (-float(np.linalg.norm(tip - (a + b) / 2)) * 0.1, 0))] if d.level == 0 else []
        m.plate(flat, radius * 0.9, base, slot, color, holes=hole, edge=0.006)


def ball_joint(m, at, up=(0, 0, 1), size=0.06):
    """A ball in a cup with a rubber gaiter and a castle nut."""
    at, up = np.asarray(at, dtype=float), C.unit(up)
    d = detail()
    m.lathe([(size * 0.95, -size * 0.75), (size * 1.1, -size * 0.55), (size * 1.1, size * 0.1), (size * 0.8, size * 0.3)], at, up, "Gunmetal")
    if d.level < 2:
        m.lathe([(size * 0.92, size * 0.2), (size * 0.98, size * 0.4), (size * 0.72, size * 0.62), (size * 0.8, size * 0.78), (size * 0.45, size * 1.05)], at, up, "BlackPlastic")
        H.bolt(m, at - up * size * 0.72, -up, size * 0.9, washer=False)


def boot(m, a, b, wide, narrow, rings=5, slot="BlackPlastic"):
    """A rubber bellows between two points."""
    a, b = np.asarray(a, dtype=float), np.asarray(b, dtype=float)
    length = float(np.linalg.norm(b - a))
    d = detail()
    if d.level > 1:
        m.lathe([(wide, 0), (narrow, length)], a, b - a, slot)
        return
    profile = [(wide * 0.92, 0.0)]
    for k in range(rings):
        r = wide + (narrow - wide) * (k + 0.5) / rings
        profile += [(r * 1.06, length * (k + 0.35) / rings), (r * 1.06, length * (k + 0.55) / rings), (r * 0.82, length * (k + 0.95) / rings)]
    profile.append((narrow, length))
    m.lathe(profile, a, b - a, slot, angle=80, sides=11 if d.level == 0 else 7)


def half_shaft(m, inner, outer, radius=0.034, cup=0.082):
    """A drive shaft with a rubber boot at each end."""
    inner, outer = np.asarray(inner, dtype=float), np.asarray(outer, dtype=float)
    way = C.unit(outer - inner)
    m.rod(inner, outer, radius, "BrushedSteel")
    m.lathe([(cup * 0.9, -0.03), (cup, -0.02), (cup, 0.05), (cup * 0.9, 0.06)], inner, way, "Gunmetal")
    boot(m, inner + way * 0.055, inner + way * 0.21, cup * 0.92, radius * 1.15)
    m.lathe([(cup * 0.9, -0.03), (cup, -0.02), (cup, 0.04), (cup * 0.9, 0.05)], outer, -way, "Gunmetal")
    boot(m, outer - way * 0.045, outer - way * 0.19, cup * 0.92, radius * 1.15)


def turnbuckle(m, a, b, radius=0.02, end=0.042, axis_a=(0, 1, 0), axis_b=(0, 0, 1), slot="BrushedSteel"):
    """A thin adjustable rod with a rod end at each side and a hexagon in the middle."""
    a, b = np.asarray(a, dtype=float), np.asarray(b, dtype=float)
    way = C.unit(b - a)
    m.rod(a + way * end * 1.6, b - way * end * 1.6, radius, slot)
    H.rod_end(m, a, axis_a, way, end)
    H.rod_end(m, b, axis_b, -way, end)
    if detail().trinkets:
        middle = (a + b) / 2
        m.rod(middle - way * 0.04, middle + way * 0.04, radius * 1.7, slot, sides=6)
