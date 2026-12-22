# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Forkful: cast tail, cowl, fenders and floor."""

import math

import numpy as np

import toylib as tk
from loader_kit import *

C = tk.contract("forkful")
WHEELS = [{**w, "pos": tuple(w["pos"])} for w in C["wheels"]]
FRONT, REAR = WHEELS[0]["pos"][1], WHEELS[2]["pos"][1]

# The body runs between the wheels, so its width is what their inner faces leave free.
HALF = 0.955
FLOOR = 1.0
# Fenders are swept around a point a little above the wheel centre.
HUB_Z, FENDER = 0.92, 0.80


def ring_of(half, low, high, top=0.24, bottom=0.12, crown=0.03, belly=0.025):
    """Control points around one cross-section: bottom middle, right side, top, left side."""
    middle = (low + high) / 2
    right = [
        (half * 0.5, low), (half - bottom * 1.3, low), (half - 0.02, low + 0.01), (half, low + bottom * 1.3),
        (half + belly, middle), (half + belly * 0.6, high - top * 1.35), (half - top * 0.22, high - top * 0.22),
        (half - top * 1.35, high + crown * 0.4), (half * 0.5, high + crown),
    ]
    return [(0.0, low), *right, (0.0, high + crown * 1.1), *[(-x, z) for x, z in reversed(right)]]


def tube_skin(rows):
    """A body volume out of rows (y, half width, underside, top)."""
    return Skin([[(x, y, z) for x, z in ring_of(w, a, b, *extra)] for y, w, a, b, *extra in rows], (0, (rows[0][0] + rows[-1][0]) / 2, 1.3), loop_v=True)


# u of a row is its place in the list; v runs 0 (bottom middle), 5 (right side), 10 (top middle), 15 (left).
# The tail slopes at its end, so that the cast letters face a camera that follows the car.
TAIL = tube_skin([
    (-2.70, 0.60, 0.82, 1.30, 0.14, 0.1), (-2.78, 0.655, 0.77, 1.36, 0.14, 0.1), (-2.83, 0.74, 0.72, 1.48, 0.17, 0.1),
    (-2.80, 0.835, 0.66, 1.70, 0.21, 0.12), (-2.64, 0.915, 0.63, 1.93), (-2.38, 0.95, 0.61, 2.065), (-2.02, HALF, 0.60, 2.105),
    (-1.60, HALF, 0.60, 2.085), (-1.16, HALF, 0.60, 2.03), (-0.72, HALF, 0.60, 1.975), (-0.32, HALF, 0.60, 1.94),
    (-0.12, 0.945, 0.605, 1.925), (-0.03, 0.905, 0.63, 1.885), (0.0, 0.85, 0.68, 1.83), (-0.03, 0.79, 0.74, 1.77),
])
COWL = tube_skin([
    (0.66, 0.80, 0.74, 2.19), (0.63, 0.86, 0.68, 2.25), (0.66, 0.92, 0.63, 2.31), (0.76, 0.95, 0.605, 2.335),
    (0.95, HALF, 0.60, 2.31), (1.14, HALF, 0.60, 2.245), (1.31, 0.945, 0.605, 2.14), (1.42, 0.905, 0.63, 2.02),
    (1.465, 0.84, 0.69, 1.91), (1.45, 0.77, 0.75, 1.83),
])


def around_ring(skin, u0, u1, holes=(), v0=0.01, v1=19.99, **more):
    """A panel that wraps the whole body; the cut runs along the bottom where nobody sees it."""
    return panel(skin, rounded(skin, [(u0, v0), (u1, v0), (u1, v1), (u0, v1)], 0.0), holes, **more)


def mirrored(uv):
    """The same outline on the left side of a body."""
    return [(u, 20 - v) for u, v in uv]


def fender_skin(y, lead, trail):
    """A pontoon fender swept from `lead` to `trail` degrees around the wheel (0 is forward, 90 is up)."""
    section = [
        (0.90, 0.865), (0.97, 0.90), (1.10, 0.945), (1.27, 0.965), (1.44, 0.962), (1.60, 0.945), (1.755, 0.925),
        (1.83, 0.87), (1.848, 0.81), (1.848, 0.765),
    ]
    rows = []
    n = 13
    for i in range(n):
        t = i / (n - 1)
        a = math.radians(lead + (trail - lead) * t)
        # The ends pull in and thin out, so the fender reads as a drop and not as a slice of a tyre.
        end = max(0.0, 1 - min(t, 1 - t) / 0.3) ** 2
        rows.append([(0.9 + (x - 0.9) * (1 - 0.03 * end), y + math.cos(a) * (r - 0.03 * end * (r > 0.8)), HUB_Z + math.sin(a) * (r - 0.03 * end * (r > 0.8))) for x, r in section])
    return Skin(rows, (1.3, y, HUB_Z))


def fender(y, lead, trail):
    """One right-hand fender with a rolled lip, rivets, a rubber step pad and piping along the body."""
    s = fender_skin(y, lead, trail)
    out = group(
        panel(s, rounded(s, [(0.02, 0.35), (11.98, 0.35), (11.98, 8.7), (0.02, 8.7)], 0.2), thick=0.05, r=0.022, step=(0.165, 0.12)).paint("BodyPaint"),
        s.bead([(0.45, 8.45), (11.55, 8.45)], 0.026, lift=-0.004).paint("BodyPaint"),
        s.bead([(0.3, 0.98), (11.7, 0.98)], 0.03).paint("TireRubber"),
    )
    if Q.fine():
        for k in range(9):
            out += s.on(rivet(0.034, 0.02, "BrushedSteel"), 0.9 + k * 10.2 / 8, 1.55)
    return out


def fenders():
    front, rear = fender(FRONT, 14, 190), fender(REAR, -10, 166)
    return both(front, rear)


WINDOW = [(8.55, 3.55), (11.0, 3.55), (11.0, 5.3), (8.55, 5.3)]


def tail():
    """The cast counterweight and the battery hood under the seat."""
    split = 8.0
    holes = [rounded(TAIL, WINDOW, 0.12), rounded(TAIL, mirrored(WINDOW), 0.12)]
    out = group(
        around_ring(TAIL, 0.3, split - 0.045, thick=0.07, r=0.028, step=(0.19, 0.125)).paint("BodyPaint"),
        around_ring(TAIL, split + 0.045, 13.8, holes, thick=0.055, r=0.022, step=(0.2, 0.12)).paint("BodyPaint"),
        # Dark lining: closes the gap between the panels and the view through the grille.
        around_ring(TAIL, 0.25, 13.85, holes, thick=0.03, r=0.0, step=(0.45, 0.35), rim=0.2, lift=-0.1).paint("InteriorDark"),
        slab(rrect(1.58, 1.06, 0.14, 0, 1.25), -0.12, -0.06, "XZ", r=0.02).paint("BlackPlastic"),
    )
    out += rear_face()
    out += kick_plate()
    # Chrome strip along the shoulder, broken at the joint.
    for a, b in ((4.6, split - 0.12), (split + 0.12, 12.2)):
        out += both(TAIL.bead([(a, 6.62), (b, 6.62)], 0.02).paint("Chrome"))
    # Filler cap and hinges of the hood. The cap sits in front of the missile rack, whose base covers the deck behind it.
    out += TAIL.on(fuel_cap(0.115), 7.41, 11.55)
    if Q.fine(1):
        for v in (8.2, 11.8):
            out += TAIL.on(hinge(0.3, 0.035), split, v, (0, 1, 0), -0.01)
    for s in (-1, 1):
        # Cast bosses that carry the rear posts of the guard.
        out += box((0.20, 0.40, 0.24), (s * 0.90, -1.52, 1.98), 0.06).paint("BodyPaint")
        out += along(bolt(0.04, 0.035), [(s * 1.0, -1.52 + d, 1.99) for d in (-0.11, 0.11)], (s, 0, 0))
    return out


def rear_face():
    """Letters, radiator grille and tow plate of the tail."""
    y = -2.72
    letters = text("FORKFUL", 0.25, 0.10, "NotoSans-BlackItalic", edge=0.014, spacing=1.14).paint("Chrome")
    out = TAIL.drape(letters.move(0, 0, -0.05), 3.72, 10.0, up=(0, 0, 1))
    out += slab(rrect(1.30, 0.62, 0.12, 0, 1.06), y + 0.2, y + 0.24, "XZ").paint("InteriorDark")
    for k in range(5):
        out += slab(rrect(1.16, 0.075, 0.03), 0, 0.17, r=0.014).turn("X", 72).move(0, y + 0.05, 0.85 + k * 0.1).paint("BrushedSteel")
    rim = np.linspace(0, 20, 57)[:-1:(1, 2, 3, 6)[Q.level]]
    out += tube(TAIL(np.full(len(rim), 0.42), rim), 0.026, closed=True).paint("Chrome")
    for x in (-0.36, 0.0, 0.36):
        out += rod((x, y + 0.09, 0.78), (x, y + 0.09, 1.34), 0.02).paint("BrushedSteel")
    # Four studs take whatever hangs at the back.
    for s in (-1, 1):
        out += cylinder(0.055, 0.30, (s * 0.47, -2.74, 1.45), "Y", 0.012).paint("ZincAlloy")
        out += bolt(0.055, 0.05).face((0, -1, 0), (s * 0.47, -2.885, 1.45))
    return out


def kick_plate():
    """What the driver's heels touch: a plate with louvres and a latch."""
    y = -0.055
    out = Group()
    for s in (-1, 1):
        for k in range(3):
            out += louvre(0.46, 0.10, 0.04, ("BlackPlastic", None), 0.6).face((0, 1, 0), (s * 0.40, y, 1.14 + k * 0.14), (0, 0, 1))
    out += cylinder(0.05, 0.05, (0, y + 0.015, 1.62), "Y", 0.012).paint("Chrome")
    out += box((0.11, 0.03, 0.028), (0, y + 0.05, 1.62), 0.01).paint("Chrome")
    return out


def cowl():
    """What stays of the cowl when its hood is gone: lower half, front plate, dashboard wall."""
    low = panel(COWL, rounded(COWL, [(0.3, 0.06), (8.7, 0.06), (8.7, 5.5), (0.3, 5.5)], 0.0), thick=0.055, r=0.022, step=(0.16, 0.12)).paint("BodyPaint")
    out = both(low)
    out += slab(rrect(1.6, 1.12, 0.1, 0, 1.28), 1.36, 1.42, "XZ", r=0.02).paint("BlackPlastic")
    out += slab(rrect(1.62, 1.42, 0.12, 0, 1.44), 0.70, 0.75, "XZ", r=0.02).paint("BlackPlastic")
    return out


def cowl_hood():
    """The part that comes off: the upper half of the cowl with badge, vents and grab handle."""
    vents = []
    for s in (-1, 1):
        for k in range(4):
            a, b = 3.95 + k * 0.5, 4.2 + k * 0.5
            vents.append(rounded(COWL, [(a, 10 + s * 0.8), (b, 10 + s * 0.8), (b, 10 + s * 2.05), (a, 10 + s * 2.05)], 0.03))
    out = group(panel(COWL, rounded(COWL, [(0.3, 5.58), (8.7, 5.58), (8.7, 14.42), (0.3, 14.42)], 0.05), vents, thick=0.055, r=0.022, step=(0.14, 0.11)).paint("BodyPaint"))
    out += COWL.drape(emblem(0.36), 6.95, 10.0, up=(0, -1, 0.3))
    # A raised spine carries the eye from the badge to the dash.
    out += COWL.bead([(1.6, 10.0), (6.0, 10.0)], 0.024).paint("Chrome")
    out += both(COWL.bead([(1.4, 6.62), (7.6, 6.62)], 0.02).paint("Chrome"))
    # Crash pad above the dash.
    pad = COWL.line([(0.95, v) for v in np.linspace(6.4, 13.6, 15)], 0.14)[0]
    out += tube(pad, 0.05).paint("Leather")
    return out


def floor():
    """The step-through between cowl and seat: sill, floor plate and mat."""
    return group(
        box((1.86, 0.80, 0.40), (0, 0.33, 0.795), 0.05).paint("BodyPaint"),
        ribbed_mat(1.62, 0.52, 0.03, 0.11).move(0, 0.33, FLOOR - 0.005),
    )


def underbody():
    """Toy base plate: flat casting with rivets, moulded gearbox and pipes, raised lettering."""
    y0, y1 = -2.55, 1.36
    low = 0.535
    out = group(slab(rrect(1.62, y1 - y0, 0.2, 0, (y0 + y1) / 2), low, 0.64, r=0.0, r_lo=0.03).paint("ZincAlloy"))

    def below(part, x, y, turn=0.0):
        """Lays a part under the plate, readable from below."""
        return part.turn("Z", turn).turn("X", 180).move(x, y, low + 0.002)

    out += below(slab(rrect(0.62, 0.78, 0.12), -0.02, 0.10, r=0.05).paint("ZincAlloy"), 0, -1.86)
    out += below(slab(rrect(0.50, 0.42, 0.1), -0.02, 0.08, r=0.04).paint("ZincAlloy"), 0, 0.98)
    for y in (REAR, FRONT - 0.28):
        out += rod((-0.80, y, low), (0.80, y, low), 0.07).paint("ZincAlloy")
    for s in (-1, 1):
        out += tube(path([(s * 0.22, -1.52, low), (s * 0.60, -1.1, low, 0.3), (s * 0.60, 0.50, low, 0.3), (s * 0.16, 0.86, low)]), 0.045).paint("ZincAlloy")
        out += lathe([(0, -0.02), (0.13, -0.02), (0.13, 0.03, 0.02), (0.06, 0.07, 0.035), (0.03, 0.045), (0, 0.045)]).face((0, 0, -1), (s * 0.30, -0.44 - s * 0.0, low)).paint("BrushedSteel")
    if Q.fine():
        out += below(text("RUG BURN", 0.13, 0.03, "NotoSans-Bold").paint("ZincAlloy"), 0, 0.12, 180).upto(0)
        out += below(text("FORKFUL  1:64", 0.13, 0.03, "NotoSans-Bold").paint("ZincAlloy"), 0, -0.14, 180).upto(0)
        out += below(emblem(0.34, "ZincAlloy", "ZincAlloy"), 0, -0.82, 180)
    return out


def axle_slots():
    """Frames of the vertical slots in which the stub axles travel."""
    out = Group()
    for w in WHEELS:
        if w["pos"][0] > 0:
            _, y, z = w["pos"]
            out += slab(stadium(1.0, 0.34).turned(90).moved(y, z), HALF - 0.06, HALF + 0.012, "YZ").paint("InteriorDark")
            out += slab(stadium(1.12, 0.46).turned(90).moved(y, z), HALF - 0.04, HALF + 0.035, "YZ", r=0.014, holes=[stadium(1.0, 0.34).turned(90).moved(y, z)]).paint("ZincAlloy")
    return both(out)
