# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Parts that several weapons share: the mounting ring, the yoke, batteries, cable ends."""

import math

import wlib
from wlib import SIDE, rounded


def ring(m):
    """`Base` of every primary: a toothed ring of diameter 1.0 on the roof with a dark pit in it."""
    m.gear("Gunmetal", 28, 0.472, 0.5, 0.085, at=(0, 0, 0.0225), hole=0.36, fill=0.58, bevel=0.008)
    race = [(0.365, 0.05), (0.445, 0.05), (0.445, 0.066), (0.365, 0.066), (0.365, 0.05)]
    m.lathe("BrushedSteel", race, sides=48)
    m.lathe("InteriorDark", [(0.37, -0.02), (0.37, 0.006)], sides=24)


def turntable(m, slot="Gunmetal", hole=0.27, radius=0.44, bolts=8, bolt_slot="ZincAlloy", phase=22.5, gaps=()):
    """The turning plate on the ring, open in the middle so that a tail can swing down into it. `gaps`
    lists (direction, half width) of channels with parallel sides that open it to the outside too;
    90 degrees is forward."""
    if gaps:
        gaps = sorted(gaps)
        for (a, wide_a), (b, wide_b) in zip(gaps, gaps[1:] + [(gaps[0][0] + 360, gaps[0][1])]):
            def side(r, sign, at, wide):
                return at + sign * math.degrees(math.asin(wide / r))
            steps = max(4, round((b - a) / 9))
            outline = (wlib.arc(radius, side(radius, 1, a, wide_a), side(radius, -1, b, wide_b), steps)
                       + wlib.arc(hole, side(hole, -1, b, wide_b), side(hole, 1, a, wide_a), steps))
            m.prism(slot, outline, 0.088, at=(0, 0, 0.106), bevel=0.012)
    else:
        plate = [(hole, 0.062), (radius, 0.062), (radius, 0.13), (radius - 0.025, 0.15), (hole, 0.15), (hole, 0.062)]
        m.lathe(slot, plate, sides=48, round=0.01, steps=1)
    r = (hole + radius) / 2 + 0.02
    for k in range(bolts):
        a = math.radians(phase + 360 * k / bolts)
        x, y = r * math.cos(a), r * math.sin(a)

        def in_channel(direction, wide):
            d = math.radians(direction)
            return x * math.cos(d) + y * math.sin(d) > 0 and abs(y * math.cos(d) - x * math.sin(d)) < wide + 0.035

        if not any(in_channel(*gap) for gap in gaps):
            m.bolt(bolt_slot, (x, y, 0.15), "Z", 0.028, 0.022)


def cheek(m, slot, x, thickness=0.07, foot=0.25, top=0.15, height=0.45, lean=0.0):
    """One upright of the yoke, seen from the side: a wide foot, a round eye at the trunnion."""
    eye = [(lean + top * math.cos(math.radians(a)), height + top * math.sin(math.radians(a)))
           for a in range(-20, 201, 11)]
    outline = rounded([(-foot, 0.13), (foot, 0.13), (foot, 0.19)] + eye + [(-foot, 0.19)], 0.02, 1)
    m.prism(slot, outline, thickness, at=(x, 0, 0), rot=SIDE, bevel=0.012)


def trunnion(m, start, end, radius=0.06, nut="Brass", z=0.45):
    """The pin a gun tilts around, on the right side: from inside the gun out through the cheek."""
    m.rod("Chrome", radius, (start, 0, z), (end, 0, z), sides=20, round=0.01)
    m.lathe(nut, [(0.1, 0), (0.1, 0.035), (0.085, 0.045)], at=(end - 0.035, 0, z), axis="X", sides=24)
    m.bolt("BrushedSteel", (end + 0.012, 0, z), "X", radius=0.055, height=0.035)


def battery(m, start, end, radius=0.095, sleeve="ColorPlastic#2f6fb7", band="ColorPlastic#e9e4d4"):
    """A round cell with its plus end at `end`."""
    a, b = wlib.Vector(start), wlib.Vector(end)
    n, axis = (b - a).length, b - a
    m.lathe(sleeve, [(radius, 0), (radius, n)], at=a, axis=axis, sides=28, round=0.018, steps=2)
    m.lathe(band, [(radius + 0.004, n * 0.68), (radius + 0.004, n * 0.86)], at=a, axis=axis, sides=28, band=True)
    m.lathe("Chrome", [(radius * 0.72, n - 0.01), (radius * 0.72, n + 0.012), (radius * 0.36, n + 0.012),
                       (radius * 0.36, n + 0.045)], at=a, axis=axis, sides=20, round=0.006, steps=1)
    m.rod("Chrome", radius * 0.75, a - axis.normalized() * 0.012, a + axis.normalized() * 0.02, sides=20)


def cable_lug(m, at, axis, radius=0.05):
    """A ring terminal under a nut: where a cable ends on a bolt."""
    m.rod("Copper", radius, at, wlib.Vector(at) + wlib.direction(axis) * 0.018, sides=16)
    m.bolt("BrushedSteel", wlib.Vector(at) + wlib.direction(axis) * 0.018, axis, radius * 0.7, 0.03)


def hazard_bar(m, width, height, depth, at=(0, 0, 0), rot=(0, 0, 0), stripe=0.1, slots=("EnamelMetal#f2b81a", "BlackPlastic")):
    """A bar with slanting stripes, made of coloured slices. Lies in the local XY plane, `depth` along Z."""
    half, slant = width / 2, height * 0.8
    count = math.ceil((width + slant) / stripe)
    for k in range(count):
        x = -half - slant + k * stripe
        corners = [(x, -height / 2), (x + stripe, -height / 2), (x + stripe + slant, height / 2), (x + slant, height / 2)]
        piece = clip(clip(corners, -half, 1), half, -1)
        if len(piece) > 2 and wlib.signed_area(piece) > 1e-5:
            m.prism(slots[k % 2], piece, depth, at=at, rot=rot)


def clip(points, x, keep):
    """The part of a convex outline right (`keep` 1) or left (-1) of a vertical line."""
    out = []
    for (ax, ay), (bx, by) in zip(points, points[1:] + points[:1]):
        inside_a, inside_b = (ax - x) * keep >= 0, (bx - x) * keep >= 0
        if inside_a:
            out.append((ax, ay))
        if inside_a != inside_b:
            t = (x - ax) / (bx - ax)
            out.append((x, ay + (by - ay) * t))
    return [p for i, p in enumerate(out) if math.dist(p, out[i - 1]) > 1e-6]


def saw_blade(m, radius, thickness, at=(0, 0, 0), axis="X", teeth=16, painted=(1, -1), hole=False, phase=0.0):
    """A circular saw blade: the same thing in the magazine, in the breech and in flight. `painted`
    lists the faces that somebody can see, `hole` opens the middle."""
    with m.at(at, axis=axis):
        outline = wlib.saw_outline(teeth, radius * 0.855, radius, phase, hook=-0.01 if hole else 0.05)
        if hole:
            inner = [(radius * 0.12 * x / math.hypot(x, y), radius * 0.12 * y / math.hypot(x, y)) for x, y in outline]
            m.plate("BrushedSteel", outline, inner, thickness, bevel=thickness * 0.16)
        else:
            m.prism("BrushedSteel", outline, thickness, bevel=thickness * 0.16)
        for side in painted:
            for slot, inner, outer in (("EnamelMetal#d8341f", 0.2, 0.56), ("EnamelMetal#f3ead2", 0.6, 0.68)):
                low, high = sorted((side * thickness * 0.4, side * thickness * 0.56))
                skin = [(radius * inner, low), (radius * outer, low), (radius * outer, high), (radius * inner, high),
                        (radius * inner, low)]
                m.lathe(slot, skin, sides=28)
            # Cream arrows on the red field and dark expansion slots show that the blade turns.
            for k in range(3):
                a = 120 * k + phase
                with m.at(rot=(0, 0, a)):
                    head = [(0.30, -0.02), (0.46, -0.02), (0.38, 0.13)]
                    shaft = [(0.345, -0.20), (0.415, -0.20), (0.415, -0.02), (0.345, -0.02)]
                    for shape in (head, shaft):
                        m.prism("EnamelMetal#f3ead2", [(radius * x, radius * y) for x, y in shape], thickness * 0.2,
                                at=(0, 0, side * thickness * 0.53))
                with m.at(rot=(0, 0, a + 60)):
                    m.box("InteriorDark", (radius * 0.15, radius * 0.045, thickness * 0.2),
                          at=(radius * 0.77, 0, side * thickness * 0.43), rot=(0, 0, 20), bevel=0.0)


# Enamel wears through to bare steel on every bend tighter than a few millimetres (a unit is a
# centimetre), so small round things that must keep their colour are moulded in it.
SHELL_RED = "ColorPlastic#c9281c"


def shell_nose(m, slots, r, z, at=(0, 0, 0), sides=18):
    """Pointed end of a high-explosive shell from height `z` up: coloured cap and brass fuse."""
    cap, fuse = slots
    m.lathe(cap, [(r, z), (r * 0.97, z + r * 0.66), (r * 0.846, z + r * 1.32), (r * 0.63, z + r * 1.9), (r * 0.44, z + r * 2.2)],
            at=at, sides=sides, band=True)
    m.lathe(fuse, [(r * 0.41, z + r * 2.05), (r * 0.41, z + r * 2.46), (r * 0.175, z + r * 2.63)], at=at, sides=max(10, sides * 2 // 3))
