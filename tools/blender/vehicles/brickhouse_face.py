# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Nose and tail of Brickhouse: brick-pattern grille, four lamps, bumpers, tail panel, badges.

The car's own theme is masonry: the grille is laid like a wall, the tail lamps are three bricks a side and the
badge is a little brick house.
"""

import math

import numpy as np

import muscle_mesh as mm
import muscle_parts as mp
from brickhouse_shape import body, nose, tail
from muscle_kit import (
    Group, Piece, block, bolt, can, dome, framed, lathe, letters, on_surface, plate, rbox, screw, sweep, wrap,
)

GRILLE = mm.outline([(-1.27, 0.80), (1.27, 0.80), (1.30, 1.135), (-1.30, 1.135)], [0.06, 0.06, 0.07, 0.07])
TAIL_PANEL = mm.outline([(-1.24, 0.90), (1.24, 0.90), (1.27, 1.285), (-1.27, 1.285)], [0.06, 0.06, 0.07, 0.07])
LAMPS = (0.785, 1.085)  # x of the inner and outer headlamp
LAMP_Z, LAMP_R = 0.966, 0.142
BRICK = ("ColorPlastic", "#b3321f")
PLATE = ("ColorPlastic", "#efe6c8")
JOINT = 0.015  # mortar between the bricks of a tail lamp


def badge(size):
    """The house of bricks, standing on z = 0, looking along +Z."""
    s = size
    out = Group()
    house = [(-0.5 * s, -0.5 * s), (0.5 * s, -0.5 * s), (0.5 * s, 0.16 * s), (0, 0.6 * s), (-0.5 * s, 0.16 * s)]
    out.add(plate(mm.outline(house, 0.05 * s, 10, 0.03 * s), 0.10 * s, 0.03 * s), "Chrome")
    courses = [(-0.40, (-0.21, 0.21), 0.38), (-0.22, (-0.30, 0.0, 0.30), 0.26), (-0.04, (-0.21, 0.21), 0.38), (0.14, (0.0,), 0.46), (0.31, (0.0,), 0.2)]
    for z, xs, w in courses:
        for x in xs:
            out.add(block(w * s, 0.14 * s, 0.08 * s).at(x * s, z * s, 0.10 * s), *BRICK, rank=2)
    return out


def _face_y(x, z):
    return nose(np.abs(x), z)


def front(out):
    """Everything in the grille opening and on the valance. Belongs to the body."""
    out.add(mp.tray(GRILLE, lambda x, z: _face_y(x, z) - 0.05, 3.02, grow=0.012, taper=0.03), "BlackPlastic")
    set_back = 0.13
    lo, hi = 0.79, 1.145
    courses = 6
    pitch = (hi - lo) / courses
    xs = np.linspace(-1.26, 1.26, 25)
    for k in range(1, courses):
        z = lo + k * pitch
        line = [(x, float(_face_y(x, z)) - set_back, z) for x in xs]
        out.add(sweep(line, [(-0.03, -0.008), (0.03, -0.008), (0.03, 0.008), (-0.03, 0.008)]), "Chrome")
    brick = 0.152
    for k in range(courses):
        z = lo + (k + 0.5) * pitch
        shift = 0.5 * brick if k % 2 else 0.0
        for n in range(-5, 6):
            x = n * brick + shift
            if abs(x) > LAMPS[0] - LAMP_R + 0.02:
                continue
            y = float(_face_y(x, z)) - set_back - 0.004
            out.add(block(0.015, 0.045, pitch).at(x, y, z), "Chrome", rank=1)
    # The mesh behind the wall is dark: only the mortar lines shine.
    out.add(rbox(1.36, 0.02, 0.36, 0.005).at(0, float(_face_y(0.0, 0.97)) - set_back - 0.075, 0.967), "InteriorDark")
    for s in (-1, 1):
        for x in LAMPS:
            y = float(_face_y(x, LAMP_Z)) - 0.055
            lamp = mp.round_lamp(LAMP_R)
            out.extend(mp.placed(lamp, (s * x, y, LAMP_Z), (0, 1, 0)))
            out.add(can(LAMP_R * 0.96, 0.18, 0.01, 24).turned(x=90).at(s * x, y - 0.02, LAMP_Z), "BlackPlastic")
        # Amber lamps low in the valance.
        x = 0.96
        y = float(_face_y(x, 0.545))
        n = body.normal(np.array([[s * x, y, 0.545]]))[0]
        base = body.project(np.array([[s * x, y, 0.545]]))[0]
        rim = mm.outline([(-0.14, -0.042), (0.14, -0.042), (0.14, 0.042), (-0.14, 0.042)], 0.03, 0.2, 0.015)
        out.add(on_surface(framed(rim, 0.016, 0.03, 0.006), base - n * 0.008, n), "Chrome", rank=1)
        out.add(on_surface(plate(mm.grown(rim, -0.012), 0.022, 0.01), base - n * 0.012, n), "SignalLens")
    # Badge in the middle of the grille.
    y = float(_face_y(0.0, 0.967)) - set_back + 0.03
    out.extend(mp.placed(badge(0.19), (0, y, 0.965), (0, 1, 0)))


def grille_trim(form):
    edge = mm.Edge(form, GRILLE, "front")
    bright = [(-0.012, -0.03), (0.040, -0.03), (0.040, 0.008), (0.030, 0.020), (0.008, 0.022), (-0.004, 0.014), (-0.012, 0.0)]
    return mm.sweep_edge("Trim", edge, bright, "Chrome")


def _contour(z, end, first, out=0.0, hug=0.055):
    """Points around nose or tail at one height, from side to side, pushed out by `out`, by `hug` less along the
    sides. It stops at y = `end`, short of the wheels."""
    centre = math.copysign(2.75, end)
    p = body.around((0, centre, z), np.radians(first - np.linspace(0, 180, 200)))
    p = p[np.abs(p[:, 1]) > abs(end)]
    n = body.normal(p)
    n[:, 2] = 0
    n /= np.linalg.norm(n, axis=1)[:, None]
    return p + n * (out - hug * n[:, :1] ** 2)


def _even(points, step, bend=7.0):
    """The same line with fewer points: at most `step` apart, and closer where it turns by `bend` degrees."""
    along = np.diff(points, axis=0)
    way = np.unwrap(np.arctan2(along[:, 1], along[:, 0]))
    turned = np.degrees(np.abs(np.diff(way, append=way[-1])))
    d = np.concatenate([[0], np.cumsum(np.hypot(np.linalg.norm(along, axis=1) / step, turned / bend))])
    t = np.linspace(0, d[-1], max(2, round(d[-1])) + 1)
    return np.column_stack([np.interp(t, d, points[:, k]) for k in range(3)])


BLADE = [
    (0.0, -0.088), (0.040, -0.090), (0.072, -0.074), (0.086, -0.046), (0.074, -0.018), (0.072, 0.0), (0.074, 0.018),
    (0.086, 0.046), (0.072, 0.074), (0.040, 0.090), (0.0, 0.088), (-0.012, 0.07), (-0.012, -0.07),
]


def _blade(points, profile=BLADE, taper=5):
    """A bumper blade along a path, its ends drawn in to a rounded point."""
    piece = sweep(points, profile)
    m, n = len(profile), len(points)
    v = piece.v.reshape(n, m, 3).copy()
    for i in range(taper):
        k = math.sqrt(1 - (1 - (i + 0.6) / (taper + 0.6)) ** 2)
        for j in (i, n - 1 - i):
            centre = points[j]
            v[j] = centre + (v[j] - centre) * np.array([1, 1, 0.45 + 0.55 * k]) * np.array([k, k, 1])
    return Piece(v.reshape(-1, 3), piece.f)


def front_bumper(out):
    """Chrome blade with two guards and a chin spoiler."""
    z = 0.70
    line = _even(_contour(z, 3.02, 90, 0.035), 0.10)
    out.add(_blade(line), "Chrome")
    for s in (-1, 1):
        x = 0.52
        y = float(_face_y(x, z)) + 0.075
        guard = rbox(0.085, 0.13, 0.27, 0.035, 2).at(s * x, y, z - 0.005)
        out.add(guard, "Chrome")
        out.add(rbox(0.05, 0.03, 0.20, 0.012).at(s * x, y + 0.062, z - 0.005), "BlackPlastic", rank=1)
        for bx in (0.86, 1.22):
            p = body.around((0, 2.75, z), np.array([math.atan2(s * bx, float(_face_y(bx, z)) - 2.75)]))[0]
            n = body.normal(p[None])[0]
            out.add(on_surface(dome(0.022, 0.012, 12, 2), p + n * 0.108, n), "Chrome", rank=2)
    # Chin spoiler: a thin lip under the valance, screwed on from below.
    chin = _even(_contour(0.50, 3.06, 90, -0.02, 0.11), 0.12)
    lip = [(-0.05, 0.0), (0.045, -0.055), (0.062, -0.052), (0.064, -0.038), (0.03, 0.0), (0.02, 0.05), (-0.05, 0.05)]
    chin[:, 2] = 0.465
    out.add(_blade(chin, lip, 6), "BlackPlastic")


def bumper_stubs(out):
    """What holds the bumpers, visible once they are gone: steel brackets with bolts."""
    for y_of, sign in ((lambda x: float(_face_y(x, 0.70)), 1), (lambda x: float(tail(x, 0.72)), -1)):
        for s in (-1, 1):
            for x in (0.52, 0.98):
                y = y_of(x)
                out.add(rbox(0.12, 0.05, 0.13, 0.012).at(s * x, y + sign * 0.012, 0.70), "Gunmetal")
                out.add(bolt(0.026, 0.020).facing((0, sign, 0)).at(s * x, y + sign * 0.036, 0.70), "BrushedSteel", rank=1)


def rear_bumper(out):
    """Chrome blade, guards and the number plate."""
    z = 0.72
    line = _even(_contour(z, -2.96, 270, 0.035), 0.10)
    out.add(_blade(line), "Chrome")
    for s in (-1, 1):
        x = 0.46
        y = float(tail(x, z)) - 0.075
        out.add(rbox(0.085, 0.13, 0.25, 0.035, 2).at(s * x, y, z), "Chrome")
        out.add(rbox(0.05, 0.03, 0.18, 0.012).at(s * x, y - 0.062, z), "BlackPlastic", rank=1)
    y = float(tail(0.0, z)) - 0.128
    rim = mm.outline([(-0.29, -0.105), (0.29, -0.105), (0.29, 0.105), (-0.29, 0.105)], 0.03, 1.0, 0.012)
    out.add(plate(rim, 0.018, 0.006).facing((0, -1, 0)).at(0, y, z), *PLATE)
    out.add(framed(rim, 0.016, 0.026, 0.005).facing((0, -1, 0)).at(0, y, z), "Chrome", rank=1)
    out.add(letters("RB 64", 0.17, 0.02, bold=0.004).facing((0, -1, 0)).at(0, y - 0.012, z - 0.004), "ColorPlastic", "#1c2f5c", rank=1)
    for s in (-1, 1):
        out.add(screw(0.014, 0.008).facing((0, -1, 0)).at(s * 0.255, y - 0.018, z + 0.07), "BrushedSteel", rank=2)


def rear(out):
    """The recessed tail panel with six brick lamps and the fuel cap."""
    floor = -3.30
    out.add(mp.tray(TAIL_PANEL, lambda x, z: tail(x, z) + 0.05, floor, grow=0.012, taper=0.02), "BlackPlastic")
    w, h = 0.262, 0.245
    z = 1.092
    for s in (-1, 1):
        for k in range(3):
            x = s * (0.46 + 0.305 * k)
            y = floor - 0.075
            rim = mm.outline([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)], 0.03, 1.0, 0.018)
            out.add(plate(rim, 0.085, 0.0).facing((0, -1, 0)).at(x, floor + 0.004, z), "BlackPlastic")
            out.add(framed(rim, 0.020, 0.030, 0.008).facing((0, -1, 0)).at(x, y, z), "Chrome")
            # Bricks of red glass. The dark joints keep the pattern readable when the lamps are bright.
            for dx, dz, long in ((0, 1, 1.0), (-0.25, 0, 0.5), (0.25, 0, 0.5), (0, -1, 1.0)):
                brick = rbox((w - 0.042) * long - JOINT, 0.040, (h - 0.042) / 3 - JOINT, 0.009)
                out.add(brick.at(x + dx * (w - 0.042), y - 0.004, z + dz * (h - 0.042) / 3), "TaillightLens")
    # Fuel cap: knurled rim, badge in the middle, hinge on top.
    y = floor - 0.02
    cap = Group()
    cap.add(lathe([(0, 0), (0.135, 0), (0.14, 0.006), (0.14, 0.05), (0.13, 0.062), (0.115, 0.064), (0.108, 0.054), (0, 0.054)], 30), "Chrome")
    for k in range(30):
        a = math.tau * k / 30
        cap.add(block(0.012, 0.012, 0.045).turned(z=math.degrees(a)).at(0.141 * math.cos(a), 0.141 * math.sin(a), 0.03), "Chrome", rank=2)
    cap.extend(badge(0.15).moved(0, 0, 0.052))
    out.extend(mp.placed(cap, (0, y, z), (0, -1, 0)))
    for s in (-1, 1):
        out.add(screw(0.016, 0.01).facing((0, -1, 0)).at(s * 1.215, floor, z + 0.13), "BrushedSteel", rank=2)
        out.add(screw(0.016, 0.01).facing((0, -1, 0)).at(s * 1.205, floor, z - 0.13), "BrushedSteel", rank=2)
    # Reversing lamps in the valance.
    for s in (-1, 1):
        x = 0.98
        p = body.project(np.array([[s * x, float(tail(x, 0.56)), 0.565]]))[0]
        n = body.normal(p[None])[0]
        rim = mm.outline([(-0.10, -0.035), (0.10, -0.035), (0.10, 0.035), (-0.10, 0.035)], 0.03, 0.2, 0.012)
        out.add(on_surface(framed(rim, 0.014, 0.024, 0.005), p - n * 0.006, n), "Chrome", rank=1)
        out.add(on_surface(plate(mm.grown(rim, -0.010), 0.016, 0.008), p - n * 0.010, n), "HeadlightLens", rank=1)


def tail_trim(form):
    edge = mm.Edge(form, TAIL_PANEL, "rear")
    bright = [(-0.010, -0.03), (0.034, -0.03), (0.034, 0.006), (0.026, 0.016), (0.008, 0.018), (-0.004, 0.010), (-0.010, 0.0)]
    return mm.sweep_edge("Trim", edge, bright, "Chrome")


def badges(out, form):
    """Name on the front fenders, engine size on the hood sides is added by the hood itself."""
    # Between the wheel opening and the door gap.
    word = letters("BRICKHOUSE", 0.115, 0.018, bold=0.0035, slant=0.25, spacing=1.08)
    for look in ("right", "left"):
        out.add(wrap(word, form, look, (1.35, 1.12), sink=0.004), "Chrome", rank=1)
    script = letters("Brickhouse", 0.15, 0.016, bold=0.003, slant=0.35)
    out.add(wrap(script, form, "top", (0.0, -2.80), sink=0.004), "Chrome", rank=1)  # between the rails of the missile rack

