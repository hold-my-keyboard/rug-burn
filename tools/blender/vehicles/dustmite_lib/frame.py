# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The tube frame of the Dustmite: rails, cage, engine cradle, belly pan, weapon ring and rack."""

import numpy as np

import buggy_kit as bk
from buggy_kit import curves as C
from buggy_kit import hardware as H

from . import dims as D


def tube(m, points, radius=D.MAIN, bend=0.2, weld=(0, 0), slot="TrimPaint"):
    m.tube(points, radius, slot, bend=bend, weld=weld, ends=(None, None))


def gusset(m, corner, a, b, size, thickness=0.032, slot="TrimPaint"):
    """A triangular plate with a lightening hole, welded into the corner between two tubes."""
    d = bk.detail()
    if not d.trinkets:
        return
    corner, a, b = np.asarray(corner, dtype=float), C.unit(a), C.unit(b)
    n = C.unit(np.cross(a, b))
    base = np.eye(4)
    base[:3, 0], base[:3, 1], base[:3, 2], base[:3, 3] = a, np.cross(n, a), n, corner
    tip = np.array([b @ a, b @ np.cross(n, a)]) * size
    outline = C.rounded([(0, 0), (size, 0), size * 0.42 * (np.array([1.0, 0]) + tip / size), tip], [0, 0.02, size * 0.5, 0.02])
    middle = (np.array([size, 0]) + tip) * 0.24
    holes = [C.circle(size * 0.12, 12, middle)] if d.level == 0 else []
    m.plate(outline, thickness, base, slot, holes=holes, edge=0.008)


def tab(m, at, axis, out, size=0.1, thickness=0.03, bolt=True, slot="TrimPaint"):
    """A pair of ears that hold a bolt: where arms, shocks and panels are fixed. `out` points away from the tube."""
    d = bk.detail()
    if not d.trinkets:
        return
    at, axis, out = np.asarray(at, dtype=float), C.unit(axis), C.unit(out)
    base = np.eye(4)
    side = np.cross(axis, out)
    base[:3, 0], base[:3, 1], base[:3, 2] = side, out, axis
    outline = C.rounded([(-size * 0.62, -size), (size * 0.62, -size), (size * 0.5, size * 0.55), (-size * 0.5, size * 0.55)], [0, 0, size * 0.48, size * 0.48])
    for sign in (-1, 1):
        ear = base.copy()
        ear[:3, 3] = at + axis * sign * 0.066
        m.plate(outline, thickness, ear, slot, edge=0.004)
    if bolt:
        H.bolt(m, at + axis * 0.081, axis, 0.062)
        H.bolt(m, at - axis * 0.081, -axis, 0.062)


def body_frame(m):
    """All tubes that never come off."""
    d = bk.detail()
    mirrored = m.mark()
    # Lower rails with the kick-up in front and behind.
    tube(m, [(0.35, D.TAIL_Y, 0.82), (0.40, -1.62, D.RAIL_Z + 0.01), (D.RAIL_X, -0.95, D.RAIL_Z - 0.01), (D.RAIL_X, 1.18, D.RAIL_Z - 0.01),
             (0.36, 1.80, 0.80), (0.33, 1.98, 0.87)], bend=0.5)
    # Belt tube along the cockpit and down into the nose.
    tube(m, [(D.BELT_X - 0.01, D.HOOP_Y, D.BELT_Z), (D.BELT_X, 0.0, D.BELT_Z), (D.BELT_X - 0.01, D.SCREEN_FOOT, D.BELT_Z - 0.01)], bend=2.0, weld=(0.05, 0.05))
    tube(m, [(0.52, 0.84, 1.14), (0.35, 1.45, 1.06), (0.19, 1.95, 0.95)], D.BRACE, bend=1.0, weld=(0.05, 0.05))
    tube(m, [(0.33, 1.965, 0.875), (0.19, 1.95, 0.95)], D.BRACE)
    # Cast nodes where the tubes meet at the front corners, also the seat of the bumper.
    m.ball((0.335, 1.972, 0.872), 0.056, "TrimPaint")
    m.ball((0.19, 1.95, 0.95), 0.043, "TrimPaint")
    # Outriggers and the brace behind the side pod.
    for y in (-0.30, 0.34):
        tube(m, [(D.RAIL_X, y, D.RAIL_Z), (0.60, y + 0.03, 0.96), (D.BELT_X, y + 0.03, D.BELT_Z)], D.BRACE, bend=0.2, weld=(0.05, 0.05))
    tube(m, [(0.47, -0.82, 0.80), (0.60, -0.28, 1.18)], D.BRACE, weld=(0.05, 0.05))
    tube(m, [(0.60, 0.40, 1.18), (0.48, 0.80, 0.80)], D.BRACE, weld=(0.05, 0.05))
    # Roof.
    tube(m, [(D.ROOF_X, D.HOOP_Y, D.ROOF_Z), (D.ROOF_X, D.SCREEN_TOP, D.ROOF_Z)], weld=(0.05, 0.05))
    tube(m, [(0.2, D.HOOP_Y, D.ROOF_Z), (0.2, D.SCREEN_TOP, D.ROOF_Z)], D.BRACE, weld=(0.05, 0.05))
    # Stays from the hoop over the engine to the tail, with the rack on them.
    tube(m, [(D.ROOF_X - 0.01, D.HOOP_Y - 0.03, 1.94), (0.47, -1.62, 1.24), (0.35, D.TAIL_Y, 0.86)], bend=0.6, weld=(0.05, 0.05))
    tube(m, [(0.50, -1.33, 1.52), (0.49, -1.50, D.SHELF_Z), (0.49, -1.99, D.SHELF_Z), (0.0, -1.99, D.SHELF_Z)], D.BRACE, bend=0.16, weld=(0.05, 0))
    tube(m, [(0.445, -1.94, D.SHELF_Z), (0.415, -1.77, 1.16)], D.BRACE, weld=(0.05, 0.05))
    tube(m, [(0.41, -1.66, 0.77), (0.46, -1.66, 1.19)], D.BRACE, weld=(0.05, 0.05))
    # From the hoop's foot to the engine cradle.
    tube(m, [(0.60, D.HOOP_Y - 0.02, 1.16), (0.40, -1.60, 0.80)], D.BRACE, weld=(0.05, 0.05))
    # Shock hoop braces back to the raked hoop.
    tube(m, [(0.465, D.SHOCK_Y - 0.02, 1.40), (0.598, 0.835, 1.22)], D.BRACE, weld=(0.05, 0.05))
    m.mirror(mirrored)

    # Hoops across the car, each one bent tube.
    main = [(0.46, D.HOOP_Y + 0.02, D.RAIL_Z), (0.635, D.HOOP_Y + 0.02, 1.22), (D.ROOF_X, D.HOOP_Y - 0.02, D.ROOF_Z)]
    tube(m, main + [(-x, y, z) for x, y, z in reversed(main)], bend=[0, 0.35, 0.2, 0.2, 0.35, 0])
    screen = [(0.46, 0.88, D.RAIL_Z), (0.62, D.SCREEN_FOOT, 1.24), (D.ROOF_X - 0.01, D.SCREEN_TOP, D.ROOF_Z)]
    tube(m, screen + [(-x, y, z) for x, y, z in reversed(screen)], bend=[0, 0.3, 0.2, 0.2, 0.3, 0])
    shock = [(0.43, D.SHOCK_Y, 0.74), (0.52, D.SHOCK_Y, 0.98), (0.48, D.SHOCK_Y, 1.47)]
    tube(m, shock + [(-x, y, z) for x, y, z in reversed(shock)], bend=[0, 0.3, 0.15, 0.15, 0.3, 0])

    # Cross tubes.
    for y, z, x, r in ((1.97, 0.87, 0.33, D.BRACE), (1.95, 0.95, 0.19, D.BRACE), (1.18, 0.71, 0.44, D.BRACE), (0.30, 0.71, 0.44, D.BRACE),
                       (-0.88, 0.71, 0.44, D.BRACE), (-1.62, 0.73, 0.40, D.BRACE), (D.TAIL_Y, 0.83, 0.36, D.MAIN),
                       (D.HOOP_Y, 1.44, 0.60, D.BRACE), (-0.17, D.ROOF_Z, D.ROOF_X, D.BRACE)):
        tube(m, [(-x, y, z), (x, y, z)], r, weld=(0.05, 0.05))
    # One long diagonal in the main hoop, and one in the tail frame.
    tube(m, [(-0.60, D.HOOP_Y, 1.40), (0.50, D.HOOP_Y - 0.02, 1.93)], D.BRACE, weld=(0.06, 0.06))

    mirrored = m.mark()
    gusset(m, (D.ROOF_X, D.HOOP_Y + 0.03, D.ROOF_Z - 0.03), (0, 1, 0), (0.1, 0.02, -1), 0.2)
    gusset(m, (D.ROOF_X, D.SCREEN_TOP - 0.02, D.ROOF_Z - 0.03), (0, -1, 0), (0.08, 0.75, -0.75), 0.17)
    gusset(m, (0.60, D.SCREEN_FOOT - 0.02, D.BELT_Z), (0, -1, 0), (-0.06, -0.62, 0.8), 0.18)
    gusset(m, (0.61, D.HOOP_Y + 0.03, D.BELT_Z), (0, 1, 0), (-0.1, 0, 1), 0.17)
    gusset(m, (0.50, D.SHOCK_Y - 0.03, 1.40), (0.1, -1, -0.2), (0.03, 0, -1), 0.15)
    # Ears for the suspension: front wishbones, rear trailing arms, shocks.
    for y in (1.28, 1.82):
        tab(m, (0.45, y, 0.74), (0, 1, 0), (1, 0, 0.15))
        tab(m, (0.49, y - 0.05 if y > 1.5 else y + 0.05, 1.02), (0, 1, 0), (1, 0, 0.1), 0.085)
    tube(m, [(0.38, 1.74, 0.79), (0.47, 1.72, 1.00), (0.50, 1.52, 1.10)], D.THIN + 0.006, bend=0.1, weld=(0.04, 0.04))
    tube(m, [(0.44, 1.32, 0.74), (0.47, 1.33, 1.00), (0.51, 1.48, 1.08)], D.THIN + 0.006, bend=0.1, weld=(0.04, 0.04))
    tab(m, (0.47, D.SHOCK_Y + 0.02, 1.535), (0, 1, 0), (0.2, 0, 1), 0.085)
    tab(m, (0.585, -0.72, 0.80), (1, 0, 0), (0, -0.2, 1), 0.1)
    tab(m, (0.60, -1.14, 1.70), (0, 1, 0), (1, 0, 0.1), 0.085)
    m.mirror(mirrored)
    if d.level < 2:
        for x in (-1, 1):
            for y in (D.HOOP_Y + 0.02, 0.88):
                m.lathe([(0.1, 0), (0.1, 0.03), (0.07, 0.045)], (x * 0.465, y, 0.735), (0, 0, 1), "TrimPaint")
                for a in range(4):
                    s = np.pi / 4 + a * np.pi / 2
                    H.bolt(m, (x * 0.465 + 0.078 * np.cos(s), y + 0.078 * np.sin(s), 0.765), (0, 0, 1), 0.035, washer=False)


def belly(m):
    """Toy underbody: a flat pressed plate with ribs, two big rivets and raised lettering, plus the pipes under it."""
    d = bk.detail()
    outline = C.rounded([(-0.36, -1.50), (0.36, -1.50), (0.45, -0.9), (0.45, 1.15), (0.33, 1.86), (-0.33, 1.86), (-0.45, 1.15), (-0.45, -0.9)],
                        [0.08, 0.08, 0.4, 0.4, 0.1, 0.1, 0.4, 0.4])
    m.plate(outline, 0.05, bk.place((0, 0, 0.645)), "ZincAlloy", edge=0.018)
    if d.trinkets:
        for x in (-0.31, 0.31):
            m.plate(C.rect(0.05, 1.9, 0.024), 0.03, bk.place((x, 0.1, 0.612)), "ZincAlloy", edge=0.012)
        for y in (-0.98, 1.22):
            m.plate(C.rect(0.5, 0.05, 0.024), 0.03, bk.place((0, y, 0.612)), "ZincAlloy", edge=0.012)
        for y in (-1.22, 1.50):
            m.lathe([(0.105, 0.0), (0.105, 0.016), (0.085, 0.022)], (0, y, 0.622), (0, 0, -1), "ZincAlloy", sides=28 if d.level == 0 else 12)
            m.lathe([(0.075, 0.0), (0.072, 0.025), (0.052, 0.042), (0.03, 0.046), (0.024, 0.02), (0, 0.02)], (0, y, 0.612), (0, 0, -1), "BrushedSteel", sides=24 if d.level == 0 else 10)
    flip = bk.place((0, 0, 0.617), rx=180)
    m.text("RUG BURN 1:64", 0.125, 0.03, flip @ bk.place((0.17, 0.05, 0), rz=90), "ZincAlloy")
    m.text("DUSTMITE", 0.2, 0.03, flip @ bk.place((-0.10, 0.05, 0), rz=90), "ZincAlloy")


def ring(m):
    """The flat ring the weapon stands on: a raised land inside a lower flange that is bolted to the roof tubes."""
    x, y, top = D.RING
    r = D.RING_R
    d = bk.detail()
    m.lathe([(r - 0.125, 0.0), (r - 0.02, 0.0), (r, 0.02), (r, 0.042), (r - 0.01, 0.052), (r - 0.062, 0.052), (r - 0.066, 0.084), (r - 0.072, 0.09),
             (r - 0.115, 0.09), (r - 0.125, 0.08)], (x, y, top - 0.09), slot="BrushedSteel", closed=True)
    m.lathe([(0, 0), (r - 0.10, 0), (r - 0.10, 0.03), (0, 0.03)], (x, y, top - 0.10), slot="Gunmetal")
    if d.bolts > 1:
        for a in C.TAU * np.arange(24) / 24:
            m.box((0.018, 0.03, 0.022), (x + np.cos(a) * (r - 0.115), y + np.sin(a) * (r - 0.115), top - 0.04), "BrushedSteel", round=0,
                  turn=(0, 0, np.degrees(a) + 90))
    for k in range(8):
        a = C.TAU * (k + 0.5) / 8
        H.socket_screw(m, (x + np.cos(a) * (r - 0.036), y + np.sin(a) * (r - 0.036), top - 0.038), (0, 0, 1), 0.042)


def rack(m):
    """The pad for the missile rack, on the shelf of tubes over the engine."""
    d = bk.detail()
    x, y, top = D.RACK
    outline = C.rect(0.62, 0.46, 0.07)
    slots = [C.rect(0.09, 0.26, 0.04, (sx, 0)) for sx in (-0.16, 0, 0.16)] if d.level < 2 else []
    m.plate(outline, 0.045, bk.place((x, y, top - 0.0225)), "BrushedSteel", holes=slots, edge=0.012)
    tube(m, [(-0.48, -1.50, D.SHELF_Z), (0.48, -1.50, D.SHELF_Z)], D.THIN + 0.004, weld=(0.04, 0.04))
    for sx in (-1, 1):
        tube(m, [(sx * 0.24, -1.99, D.SHELF_Z), (sx * 0.24, -1.50, D.SHELF_Z)], D.THIN + 0.004, weld=(0.04, 0.03))
        for sy in (-1, 1):
            H.bolt(m, (x + sx * 0.255, y + sy * 0.175, top), (0, 0, 1), 0.06)
