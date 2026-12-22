# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Moulded plastic of the Dustmite: nose, side pods and roof. Each is a part that can be lost."""

import numpy as np

import buggy_kit as bk
from buggy_kit import curves as C
from buggy_kit import hardware as H
from buggy_kit import panels as P

from . import dims as D

WALL = 0.045


# ---------------------------------------------------------------------------------------------
# Nose


def _nose_row(y, half, top, shoulder, bottom, crown=0.0):
    """Half a cross-section from the middle of the top to the lower edge."""
    side = half * 1.03
    return [
        (0.0, y, top + crown), (half * 0.34, y, top + crown * 0.7), (half * 0.66, y, top - 0.012), (half * 0.93, y, shoulder + (top - shoulder) * 0.45),
        (side, y, shoulder - 0.02), (side, y, shoulder - (shoulder - bottom) * 0.42), (half * 0.97, y, bottom + (shoulder - bottom) * 0.18), (half * 0.86, y, bottom),
    ]


NOSE = P.Skin([
    _nose_row(0.835, 0.555, 1.435, 1.27, 0.735),
    _nose_row(0.96, 0.535, 1.405, 1.235, 0.735),
    _nose_row(1.18, 0.485, 1.345, 1.165, 0.74),
    _nose_row(1.42, 0.425, 1.265, 1.085, 0.75, 0.004),
    _nose_row(1.66, 0.355, 1.18, 1.005, 0.775, 0.008),
    _nose_row(1.86, 0.29, 1.10, 0.945, 0.81, 0.01),
    _nose_row(2.00, 0.245, 1.035, 0.925, 0.845, 0.008),
    _nose_row(2.09, 0.175, 0.98, 0.92, 0.875, 0.004),
    _nose_row(2.115, 0.09, 0.945, 0.92, 0.895),
    _nose_row(2.12, 0.0, 0.92, 0.92, 0.92),
], mirror=True, inside=(0, 1.3, 0.9))


def nose_vents(side):
    """Three slanted slots on the shoulder, seen from above."""
    out = []
    for k in range(3):
        y = 1.10 + 0.105 * k
        x = 0.315 - 0.024 * k
        out.append(C.shape([(side * (x - 0.085), y - 0.02), (side * (x + 0.085), y + 0.028), (side * (x + 0.085), y + 0.068), (side * (x - 0.085), y + 0.02)], 0.019))
    return out


def nose(m):
    """Part_Hood: the beak, with vents, pins, a number field and the emblem on its tip."""
    d = bk.detail()
    slots = [P.from_top(f) for s in (-1, 1) for f in nose_vents(s)] if d.level < 2 else []
    # The lower edge sweeps up towards the wheels so that the frame shows underneath.
    sill = P.from_side(C.shape([(0.5, 0.79), (0.98, 0.79), (1.25, 0.86), (1.62, 0.885), (1.95, 0.80), (2.5, 0.80), (2.5, 2.0), (0.5, 2.0)], 0.02))
    P.panel(m, NOSE, WALL, keep=P.inside(sill, P.half(1, 0.862), *[P.without(f) for f in slots]))
    if slots:
        # Dark mesh behind the vents.
        for s in (-1, 1):
            field = P.from_top(C.shape([(s * 0.18, 1.04), (s * 0.44, 1.12), (s * 0.40, 1.42), (s * 0.15, 1.34)], 0.03))
            P.panel(m, NOSE, 0.03, "BlackPlastic", keep=field, lift=-0.052)
    if not d.trinkets:
        return
    # A rolled seal along the cowl.
    path = []
    for x in np.linspace(-0.5, 0.5, 15 if d.level == 0 else 7):
        hit = NOSE.above(x, 0.872)
        path.append(hit[0] + hit[1] * 0.004)
    m.pipe(C.smooth(path, 3 if d.level == 0 else 1), 0.024, "BlackPlastic", ends=("round", "round"))
    # Hood pins with their clips.
    for s in (-1, 1):
        at, up = NOSE.above(s * 0.20, 1.80)
        m.lathe([(0.052, -0.01), (0.052, 0.008), (0.044, 0.014)], at, up, "Chrome")
        m.rod(at, at + up * 0.075, 0.016, "Chrome", edge=0.006)
        if d.level == 0:
            clip = at + up * 0.045
            side = C.unit(np.cross(up, (0.3 * s, 1, 0)))
            along = np.cross(side, up)
            loop = [clip - side * 0.05, clip + side * 0.055, clip + side * 0.085 + along * 0.03, clip + side * 0.055 + along * 0.06, clip + side * 0.02 + along * 0.02]
            m.pipe(C.smooth(loop, 5), 0.0085, "Chrome", sides=6)
    emblem(m)


def emblem(m):
    """The mite: a round enamel badge with a small six-legged bug."""
    d = bk.detail()
    at, up = NOSE.above(0.0, 1.955)
    base = bk.axis_matrix(at - up * 0.004, up, up=(0, 1, 0.3))
    m.plate(C.circle(0.075, 28 if d.level == 0 else 12), 0.026, base, "Chrome", edge=0.008)
    if d.level:
        return
    lift = base @ bk.place((0, 0, 0.012))
    m.plate(C.circle(0.061, 24), 0.008, lift, "BlackPlastic", edge=0)
    body = lift @ bk.place((0, 0, 0.004))
    m.lathe([(0.026, 0), (0.024, 0.008), (0.014, 0.015), (0, 0.017)], (body @ (0, -0.008, 0, 1))[:3], up, "Chrome")
    m.lathe([(0.013, 0), (0.011, 0.007), (0, 0.011)], (body @ (0, 0.026, 0, 1))[:3], up, "Chrome")
    for s in (-1, 1):
        for a, y in ((38, 0.012), (0, -0.008), (-38, -0.028)):
            m.box((0.034, 0.007, 0.01), (s * 0.034, y, 0.002), "Chrome", round=0, turn=(0, 0, s * a), m=body)


# ---------------------------------------------------------------------------------------------
# Side pods


def _pod_row(y, out, top, bottom, inner=0.60):
    """The right pod: from its inner upper edge over the outside to its inner lower edge."""
    h = top - bottom
    return [
        (inner, y, top - 0.045), (inner + (out - inner) * 0.35, y, top + 0.004), (out - 0.045, y, top - 0.012), (out + 0.002, y, top - h * 0.20),
        (out + 0.012, y, top - h * 0.45), (out - 0.004, y, bottom + h * 0.30), (out - 0.055, y, bottom + h * 0.06), (inner + (out - inner) * 0.4, y, bottom - 0.006),
        (inner - 0.02, y, bottom + 0.004),
    ]


POD = P.Skin([
    _pod_row(-0.765, 0.700, 1.13, 0.80, 0.62),
    _pod_row(-0.735, 0.785, 1.185, 0.755, 0.61),
    _pod_row(-0.64, 0.855, 1.225, 0.715),
    _pod_row(-0.44, 0.885, 1.235, 0.695),
    _pod_row(-0.15, 0.895, 1.222, 0.69),
    _pod_row(0.15, 0.893, 1.195, 0.69),
    _pod_row(0.42, 0.878, 1.158, 0.70),
    _pod_row(0.60, 0.855, 1.125, 0.715),
    _pod_row(0.70, 0.838, 1.105, 0.73),
    _pod_row(0.76, 0.828, 1.095, 0.74),
], inside=(0.55, 0.0, 0.95))


def pod(m):
    """Part_SideRight: a pontoon with an open air intake in front, brake vents at the back and a step on top."""
    d = bk.detail()
    # The mouth is cut on a slant; three slots breathe out at the back.
    mouth = P.from_side(C.shape([(-1.2, 0.4), (0.74, 0.4), (0.66, 1.5), (-1.2, 1.5)], 0.0))
    holes = []
    if d.level < 2:
        for k in range(3):
            y = -0.635 + 0.118 * k
            holes.append(P.without(P.from_side(C.shape([(y - 0.022, 0.86), (y + 0.022, 0.86), (y + 0.072, 1.07), (y + 0.028, 1.07)], 0.021), 1)))
    P.panel(m, POD, WALL, keep=P.inside(mouth, *holes))
    if d.level > 2:
        return
    # Dark liners close the mouth and show in the slots.
    back = C.inset(POD.section(0.55)[::-1], 0.052)
    m.plate(back, 0.03, bk.front_plane(0.55), "BlackPlastic", edge=0)
    if d.level < 2:
        P.panel(m, POD, 0.03, "BlackPlastic", keep=P.from_side(C.shape([(-0.70, 0.82), (-0.28, 0.82), (-0.28, 1.11), (-0.70, 1.11)], 0.03), 1), lift=-0.052)
    if not d.trinkets:
        return
    # A grille of thin bars in the mouth.
    outline = C.inset(POD.section(0.62)[::-1], 0.04)
    left, right, low, high = outline[:, 0].min(), outline[:, 0].max(), outline[:, 1].min(), outline[:, 1].max()
    shape = C.shape(outline, 0)

    def span(fixed, vertical):
        t = np.linspace(low, high, 120) if vertical else np.linspace(left, right, 120)
        inside = shape(np.full_like(t, fixed), t) < 0 if vertical else shape(t, np.full_like(t, fixed)) < 0
        return (t[inside][0], t[inside][-1]) if inside.sum() > 4 else None

    for x in np.linspace(left + 0.045, right - 0.045, 4):
        reach = span(x, True)
        if reach:
            m.rod((x, 0.60, reach[0]), (x, 0.60, reach[1]), 0.011, "BrushedSteel", sides=6)
    for z in np.linspace(low + 0.07, high - 0.07, 4):
        reach = span(z, False)
        if reach:
            m.rod((reach[0], 0.607, z), (reach[1], 0.607, z), 0.011, "BrushedSteel", sides=6)
    # Four quarter-turn fasteners hold the pod.
    for y, z in ((0.58, 1.03), (0.56, 0.80), (-0.20, 0.785), (-0.20, 1.155)):
        hit = POD.beside(y, z)
        if hit is not None:
            H.cross_screw(m, hit[0], hit[1], 0.028, "BrushedSteel")


def pod_right(m):
    pod(m)
    filler(m)


def pod_left(m):
    pod(m)
    m.move(0, np.diag([-1.0, 1, 1, 1]))


def filler(m):
    """Fuel filler with a knurled cap, on the right pod only."""
    d = bk.detail()
    if not d.trinkets:
        return
    hit = POD.above(0.775, 0.20)
    at, up = hit
    m.lathe([(0.075, -0.02), (0.085, 0.006), (0.07, 0.016), (0.055, 0.016)], at, up, "BrushedSteel")
    m.plate(H.knurl(0.058, 14, 0.006) if d.level == 0 else C.circle(0.056, 10), 0.045, bk.axis_matrix(at + up * 0.035, up), "Chrome", edge=0.006)
    if d.level == 0:
        m.box((0.016, 0.085, 0.022), (0, 0, 0.066), "Chrome", round=0.006, m=bk.axis_matrix(at, up))


# ---------------------------------------------------------------------------------------------
# Roof


def _roof_row(y, half, z, drop=0.055):
    return [(0, y, z), (half * 0.35, y, z), (half * 0.68, y, z - 0.004), (half * 0.90, y, z - 0.02), (half * 1.0, y, z - drop), (half * 1.02, y, z - drop - 0.05)]


ROOF = P.Skin([
    _roof_row(0.47, 0.50, 2.012, 0.03),
    _roof_row(0.43, 0.54, 2.035, 0.035),
    _roof_row(0.32, 0.585, 2.075, 0.05),
    _roof_row(0.12, 0.61, 2.096),
    _roof_row(-0.20, 0.622, 2.100),
    _roof_row(-0.55, 0.622, 2.100),
    _roof_row(-0.82, 0.615, 2.098),
    _roof_row(-0.96, 0.60, 2.105),
    _roof_row(-1.04, 0.59, 2.125, 0.06),
    _roof_row(-1.08, 0.585, 2.142, 0.065),
], mirror=True, inside=(0, -0.3, 1.7))


def roof(m):
    """Part_Topside: a roof skin with a peak in front, a lip behind and a round opening for the weapon ring."""
    d = bk.detail()
    corners = [(-0.60, -1.055), (0.60, -1.055), (0.68, -0.5), (0.68, 0.1), (0.52, 0.45), (-0.52, 0.45), (-0.68, 0.1), (-0.68, -0.5)]
    outline = P.from_top(C.shape(C.rounded(corners, [0.09, 0.09, 0.3, 0.3, 0.12, 0.12, 0.3, 0.3])))
    hole = P.without(P.from_top(C.disc(D.RING[0], D.RING[1], D.RING_R + 0.035)))
    loops = P.panel(m, ROOF, 0.036, keep=P.inside(outline, hole))
    for s in (-1, 1):
        # Pressed strakes along both sides.
        path = [ROOF.above(s * x, y)[0] - (0, 0, 0.004) for x, y in ((0.40, 0.30), (0.475, 0.12), (0.492, -0.2), (0.492, -0.62), (0.47, -0.90))]
        if d.level < 2:
            m.pipe(C.smooth(path, 5 if d.level == 0 else 2), 0.017, "BodyPaint", ends=("round", "round"), sides=6 if d.level == 0 else 5)
    if not d.trinkets:
        return
    # A rubber lip around the opening, and clamps that hold the skin on the cage.
    ring = min(loops, key=lambda loop: abs(len(loop[0]) - 40) + 100 * abs(np.linalg.norm(loop[0][0][:2] - np.array(D.RING[:2])) - D.RING_R - 0.03))
    m.pipe(ring[0] - ring[1] * 0.016 + ring[2] * -0.004, 0.026, "BlackPlastic", closed=True, sides=6 if d.level == 0 else 5)
    for s in (-1, 1):
        for y in (0.16, -0.88):
            at, up = ROOF.above(s * 0.36, y)
            H.cross_screw(m, at - up * 0.012, up, 0.036)
            m.lathe([(0.062, -0.09), (0.062, -0.036)], at, (0, 0, 1), "BlackPlastic")
