# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Forkful: overhead guard, roof, seat, controls, lamps, mirrors, beacon, aerial and exhaust stack."""

import math

import numpy as np

from forkful_body import C, FLOOR, TAIL
from loader_kit import *

MOUNT = tuple(C["primary_mount"])
TUBE = 0.082
TOP = 3.70
# Middle and top of the seat cushion (y, z), hub and axis of the steering wheel, foot of the first lever and how
# far the driver has pushed it. Seat, controls and driver are all laid out from these.
SEAT = (-0.38, 2.24)
WHEEL = (np.array([0.0, 0.21, 2.62]), unit(np.array([0.0, -0.74, 0.67])))
LEVERS, PUSH = (0.71, -0.21, 2.075), 24
REST = 1.45  # top of the plate for the feet


def post_at(z, front=True):
    """Middle of the right front or rear post at a height between its bends."""
    a, b = ((1.005, 1.22, 1.80), (0.865, 0.62, TOP)) if front else ((0.905, -1.52, 2.0), (0.865, -1.46, TOP))
    t = (z - a[2]) / (b[2] - a[2])
    return np.array([lerp(p, q, t) for p, q in zip(a, b)])


def hoop(s):
    """One side of the overhead guard: a single tube from the front fender over the roof down to the tail.

    The rear post stands almost upright, because the missile rack is as wide as the guard and begins at y = -1.62."""
    return path([(s * 1.005, 1.22, 1.78), (s * 0.865, 0.62, TOP, 0.34), (s * 0.865, -1.46, TOP, 0.34), (s * 0.905, -1.52, 1.95)])


def guard():
    """Hoops, cross tubes, bars and the ring that carries the weapon."""
    out = Group()
    for s in (-1, 1):
        out += tube(hoop(s), TUBE).paint("TrimPaint")
        foot = lathe([(TUBE * 1.02, 0), (0.135, 0, 0.012), (0.12, 0.05, 0.02), (TUBE * 1.02, 0.08)], ring=True).paint("Gunmetal")
        out += foot.face((0, 0.035, 1), (s * 0.904, -1.517, 2.09))
        out += lathe([(0, -0.05), (0.16, -0.05), (0.15, 0.03, 0.03), (TUBE, 0.05), (0, 0.05)]).face((-s * 0.02, 0.15, 1), (s * 1.0, 1.215, 1.835)).paint("BodyPaint")
        out += foot.face((-s * 0.07, -0.30, 1), tuple(post_at(1.87) * [s, 1, 1]))
        # Grab handle on the front post.
        a, b = post_at(2.55), post_at(3.02)
        off = np.array([0.0, -0.16, -0.04])
        grab = path([tuple(p * [s, 1, 1]) for p in (a, a + off)] + [tuple(p * [s, 1, 1]) for p in (b + off, b)], 0.07)
        out += tube(grab, 0.028).paint("BlackPlastic")
    for y in (0.40, -1.28):
        out += rod((-0.86, y, TOP), (0.86, y, TOP), TUBE * 0.85).paint("TrimPaint")
    x, y, z = MOUNT
    for dy in (-0.36, 0.36):
        out += box((1.74, 0.15, 0.13), (0, y + dy, 3.715), 0.03).paint("TrimPaint")
    for s in (-1, 1):
        out += rod((s * 0.62, 0.40, TOP), (s * 0.62, -1.28, TOP), 0.034).paint("TrimPaint")
        for a, b in ((0.40, y + 0.36), (y - 0.36, -1.28)):
            out += rod((s * 0.30, a, TOP), (s * 0.30, b, TOP), 0.034).paint("TrimPaint")
    out += lathe([(0.27, z - 0.21), (0.44, z - 0.21, 0.02), (0.44, z - 0.10), (0.5, z - 0.10, 0.02), (0.5, z, 0.025), (0.27, z, 0.02)], (x, y, 0), ring=True).paint("Gunmetal")
    out += around(bolt(0.032, 0.026).move(0.39, 0, 0), 8).move(x, y, z - 0.002)
    return out


def roof():
    """The roof sheet with pressed ribs: the part that comes off."""
    rows = []
    for y, drop in ((-1.72, 0.05), (-1.55, 0.02), (-1.2, 0.005), (-0.5, 0.0), (0.2, 0.0), (0.62, 0.01), (0.86, 0.05), (0.98, 0.13)):
        rows.append([(x, y, 3.885 - drop - 0.07 * abs(x) ** 2.4) for x in (-1.06, -0.98, -0.8, -0.4, 0.0, 0.4, 0.8, 0.98, 1.06)])
    s = Skin(rows, (0, -0.5, 0))
    hole = s.find("XY", circle(0.60, MOUNT[0], MOUNT[1]).p, (3.0, 4.0))
    out = group(panel(s, rounded(s, [(0.1, 0.1), (6.9, 0.1), (6.9, 7.9), (0.1, 7.9)], 0.16), [hole], thick=0.05, r=0.02, step=(0.2, 0.16)).paint("BodyPaint"))
    out += tube(s(hole[:, 0], hole[:, 1]) + np.array([0, 0, 0.004]), 0.028, closed=True).paint("Chrome")
    for x in (1.25, 6.75):
        out += s.bead([(0.75, x), (6.0, x)], 0.024).paint("BodyPaint")
    for u in (0.75, 5.35):
        for v in (0.95, 7.05):
            out += s.on(lathe([(0, -0.02), (0.055, -0.02), (0.055, 0.02, 0.01), (0.03, 0.042, 0.015), (0, 0.045)]).paint("Chrome"), u, v)
    return out


def seat():
    """Tuck-and-roll bucket seat on a low sprung base."""
    y, z = SEAT
    out = group(box((0.60, 0.56, 0.10), (0, y, z - 0.29), 0.03).paint("BlackPlastic"))
    out += box((0.64, 0.60, 0.045), (0, y, z - 0.215), 0.018).paint("TireRubber")
    out += slab(rrect(0.94, 0.74, (0.16, 0.16, 0.05, 0.05), 0, y - 0.05), z - 0.18, z - 0.12, r=0.028).paint("TrimPaint")
    # Most of the cushion is under the driver. Its front falls away below the thighs.
    with Q.finer(0.7):
        for part, drop in zip(rolls(0.84, 0.72, 0.15, 5), (0.0, 0.0, 0.015, 0.045, 0.10)):
            out += part.move(0, y + 0.02, z - 0.15 - drop)
    with Q.finer(1.8):
        shell = rrect(0.94, 1.0, (0.12, 0.12, 0.26, 0.26), 0, 0.50)
        frame = rrect(0.74, 0.80, 0.18, 0, 0.51)
    back = group(
        slab(shell, -0.085, -0.02, r=0.028).paint("TrimPaint"),
        rolls(0.82, 0.84, 0.14, 6, bow=0.08).move(0, 0.49, -0.035),
        # The chase camera looks at the rear of it all the time: a pressed frame, the badge and a pocket for papers.
        slab(frame, -0.099, -0.08, r=0.0, r_lo=0.012).paint("TrimPaint"),
        slab(rrect(0.50, 0.27, 0.05, 0, 0.32), -0.150, -0.09, r=0.0, r_lo=0.025).paint("Leather"),
        slab(rrect(0.53, 0.12, (0.06, 0.06, 0.02, 0.02), 0, 0.405), -0.166, -0.09, r=0.0, r_lo=0.012).paint("Leather"),
        cylinder(0.024, 0.02, (0, 0.375, -0.170), r=0.006).paint("Brass"),
        emblem(0.25).turn("Y", 180).move(0, 0.70, -0.098),
        [rivet(0.018).turn("Y", 180).move(s * 0.40, h, -0.085) for s in (-1, 1) for h in (0.14, 0.50, 0.80)],
    )
    # Stands the flat-lying back rest up and leans it.
    out += back.turn("X", 90).turn("Z", 180).turn("X", 11).move(0, y - 0.40, z - 0.16)
    for s in (-1, 1):
        out += box((0.055, 0.46, 0.055), (s * 0.50, y - 0.13, z + 0.24), 0.022).paint("BlackPlastic")
        out += rod((s * 0.49, y - 0.36, z + 0.24), (s * 0.49, y - 0.40, z - 0.12), 0.022).paint("Chrome")
    return out


def driver():
    """The one at the wheel: left hand on the rim, right hand on the lever that lifts, heels on the toe board."""
    y, z = SEAT
    hub, axis = WHEEL
    left = hub + np.array([-0.268, 0.0, 0.0])
    right = np.array(LEVERS) + np.array([0.0, 0.30 * math.sin(math.radians(PUSH)), 0.30 * math.cos(math.radians(PUSH))])
    return person(
        hip=(0, y - 0.12, z), hands=[tuple(left), tuple(right)], feet=[(-0.23, 0.27, REST + 0.01), (0.23, 0.27, REST + 0.01)],
        grip=(0, 0.62, 0.78), size=1.06, lean=8, turn=9, nod=-3, suit="ColorPlastic#34597f", glove="ColorPlastic#6b4226",
    )


def controls():
    """Steering column and wheel with its spinner knob, dash gauges, hydraulic levers, hand brake, pedals."""
    hub, axis = WHEEL
    out = group(rod(hub - axis * 0.68, hub, 0.05).paint("BlackPlastic"), ring(0.27, 0.033, hub, axis).paint("BlackPlastic"))
    out += lathe([(0, 0), (0.11, 0), (0.09, 0.06, 0.02), (0.075, 0.06), (0.065, 0.12, 0.02), (0, 0.12)]).face(axis, hub - axis * 0.65).paint("TireRubber")
    out += cylinder(0.075, 0.06, hub, axis, 0.015).paint("Chrome")
    side = np.array([1.0, 0.0, 0.0])
    up = np.cross(axis, side)
    for a in (90, 210, 330):
        d = side * math.cos(math.radians(a)) + up * math.sin(math.radians(a))
        out += rod(hub + d * 0.05, hub + d * 0.265, 0.02).paint("Chrome")
    knob = hub + (side * math.cos(2.5) + up * math.sin(2.5)) * 0.27
    out += lathe([(0, 0.02), (0.02, 0.02), (0.045, 0.07, 0.03), (0.03, 0.105, 0.02), (0, 0.11)]).face(axis, knob).paint("ColorPlastic", "#f1ead6")
    # Dash.
    for x, r, share in ((-0.36, 0.10, 0.62), (0.0, 0.125, 0.35), (0.36, 0.10, 0.8)):
        out += gauge(r, share).face((0, -1, 0), (x, 0.692, 1.97), (0, 0, 1))
    for k, color in enumerate(("#c8281e", "#f5b800", "#3a9d4a")):
        out += lathe([(0, -0.01), (0.03, -0.01), (0.03, 0.02, 0.01), (0, 0.028)]).face((0, -1, 0), (0.56 + k * 0.075, 0.70, 1.84)).paint("ColorPlastic", color)
    # Lever console right of the seat, hand brake left of it.
    out += box((0.17, 0.44, 0.16), (0.71, -0.34, 2.00), 0.03).paint("BlackPlastic")
    x, y, z = LEVERS
    for k, color in enumerate(("#c8281e", "#f5b800", "#f1ead6")):
        out += lever(0.30 - 0.03 * k, color, (-PUSH, 4, 10)[k]).move(x, y - k * 0.13, z)
    out += lever(0.34, "#16171a", 24).move(-0.70, -0.42, 1.955)
    # The seat is high, so the feet rest on a ribbed steel plate on brackets, with the pedals in front of it.
    out += slab(rrect(1.36, 0.56, 0.05, 0, 0.43), REST - 0.04, REST, r=0.012).paint("BrushedSteel")
    for k in range(5):
        out += rod((-0.60, 0.21 + k * 0.105, REST + 0.002), (0.60, 0.21 + k * 0.105, REST + 0.002), 0.012).paint("BrushedSteel")
    for s in (-1, 1):
        out += slab(outline([(0.24, REST - 0.03), (0.72, REST - 0.03), (0.72, 1.12), (0.64, 1.12)]), s * 0.56 - 0.022, s * 0.56 + 0.022, "YZ").paint("ZincAlloy")
    for x, w in ((-0.23, 0.15), (0.23, 0.14), (0.44, 0.11)):
        out += box((w, 0.20, 0.035), (0, 0, 0), 0.012).face((0, -0.80, 0.60), (x, 0.60, REST + 0.17), (0, 0, 1)).paint("TireRubber")
        out += rod((x, 0.61, REST + 0.17), (x, 0.71, REST + 0.05), 0.016).paint("BrushedSteel")
    return out


def lamps():
    """Work lamps and mirrors on the front posts, tail lamps in bullet pods."""
    out = Group()
    for x, y, z in C["headlights"]:
        s = 1 if x > 0 else -1
        a = post_at(z) * [s, 1, 1]
        out += headlamp(0.165, 0.2).face((0, 1, 0), (x, y, z))
        out += rod(a, (x, a[1], z), 0.032).paint("BlackPlastic")
        out += tube(path([(x - 0.19, y - 0.06, z), (x - 0.19, a[1], z, 0.05), (x + 0.19, a[1], z, 0.05), (x + 0.19, y - 0.06, z)]), 0.022).paint("BlackPlastic")
        m = post_at(2.80) * [s, 1, 1]
        out += tube(path([tuple(m), (s * 1.10, m[1] + 0.02, 2.80, 0.05), (s * 1.24, m[1] + 0.02, 2.90)]), 0.02).paint("Chrome")
        out += mirror_disc(0.15).face((-s * 0.25, -1, 0.05), (s * 1.24, m[1] + 0.01, 2.90))
        for at in (a, m):
            out += cylinder(TUBE * 1.18, 0.07, at, post_at(3.0) * [s, 1, 1] - post_at(2.0) * [s, 1, 1], 0.012).paint("BlackPlastic")
    for x, y, z in C["taillights"]:
        out += lathe([(0, 0.0), (0.148, 0.0), (0.148, 0.04, 0.02), (0.11, 0.15, 0.2), (0.04, 0.245, 0.05), (0, 0.26)], (x, y, z), "Y").paint("BodyPaint")
        out += taillamp(0.12, 0.05).face((0, -1, 0), (x, y - 0.01, z))
    return out


def beacon():
    """Amber warning light in a wire cage on a bracket at the right rear post."""
    x, y, z = 1.24, -1.49, 3.18
    out = group(
        lathe([(0, z), (0.16, z, 0.02), (0.16, z + 0.07, 0.02), (0, z + 0.07)], (x, y, 0)).paint("BlackPlastic"),
        lathe([(0, z + 0.05), (0.125, z + 0.05), (0.125, z + 0.27, 0.07), (0, z + 0.31)], (x, y, 0)).paint("SignalLens").upto(3),
        box((0.36, 0.1, 0.05), (1.07, y, z - 0.01), 0.015).paint("BlackPlastic"),
    )
    for a in (0, 90):
        cage = path([(0.147, 0, z + 0.06), (0.147, 0, z + 0.34, 0.1), (-0.147, 0, z + 0.34, 0.1), (-0.147, 0, z + 0.06)])
        out += tube(cage, 0.012).turn("Z", a + 45).move(x, y).paint("Chrome")
    return Node("Beacon_0", out, (x, y, z))


def aerial():
    """Whip aerial on the right rear fender."""
    x, y, z = 1.30, -2.02, 1.875
    out = group(
        lathe([(0, z - 0.02), (0.065, z - 0.02), (0.065, z + 0.02, 0.01), (0.04, z + 0.06, 0.02), (0.025, z + 0.10), (0, z + 0.10)], (x, y, 0)).paint("BlackPlastic"),
        spring((x, y, z + 0.09), (x, y, z + 0.24), 0.02, 0.007, 7),
        tube(spline([(x, y, z + 0.22), (x, y - 0.03, z + 0.8), (x, y - 0.12, z + 1.45)], 0.2), [0.013 - 0.0015 * k for k in range(len(spline([(x, y, z + 0.22), (x, y - 0.03, z + 0.8), (x, y - 0.12, z + 1.45)], 0.2)))]).paint("BlackPlastic"),
        lathe([(0, -0.03), (0.03, -0.018, 0.02), (0.03, 0.018, 0.02), (0, 0.03)], (x, y - 0.12, z + 1.46)).paint("ColorPlastic", "#f5b800"),
    )
    return Node("Antenna_0", out, (x, y, z))


def exhaust():
    """The stack on the left: pipe out of the tail, silencer under a perforated shield, chrome tip with rain flap."""
    x, y = -1.13, -1.84
    out = group(cylinder(0.115, 0.86, (x, y, 2.72), r=0.05).paint("BrushedSteel"))
    out += pipe(path([(x, y, 3.05), (x, y, 3.36), (x, y - 0.24, 3.52)], 0.16), 0.075, 0.055).paint("Chrome")
    out += tube(path([(-0.80, y, 2.0), (-0.95, y, 2.16), (x, y, 2.2), (x, y, 2.4)], 0.1), 0.07).paint("Chrome")
    rows = [[(x + 0.15 * math.cos(a), y + 0.15 * math.sin(a), h) for a in np.linspace(math.radians(70), math.radians(290), 9)] for h in np.linspace(2.36, 3.06, 6)]
    shield = Skin(rows, (x, y, 2.7), through=True)
    slots = [rounded(shield, [(0.55 + i * 1.02, 0.7 + j * 1.45), (0.55 + i * 1.02 + 0.32, 0.7 + j * 1.45), (0.55 + i * 1.02 + 0.32, 1.6 + j * 1.45), (0.55 + i * 1.02, 1.6 + j * 1.45)], 0.018) for i in range(4) for j in range(5)] if Q.fine() else []
    out += panel(shield, rounded(shield, [(0, 0), (5, 0), (5, 8), (0, 8)], 0.02), slots, thick=0.016, r=0.006, step=0.2).paint("Chrome")
    a = post_at(2.90, front=False) * [-1, 1, 1]
    out += rod(a, (x, y, 2.90), 0.026).paint("Gunmetal")
    out += lathe([(0.112, 2.86), (0.13, 2.86, 0.01), (0.13, 2.94, 0.01), (0.112, 2.94)], (x, y, 0), ring=True).paint("Gunmetal")
    # The flap that keeps the rain out stands half open.
    d = unit(np.array([0, -0.24, 0.16]))
    tip = np.array([x, y - 0.24, 3.52]) + d * 0.005
    out += cylinder(0.082, 0.014, tip + np.array([0, -0.015, 0.075]), unit(d + np.array([0, 0.9, 0.5])), 0.004).paint("Chrome")
    return Node("Exhaust_L", out, (-0.80, y, 2.05))
