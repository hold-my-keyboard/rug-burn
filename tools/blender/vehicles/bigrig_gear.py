# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Truck equipment shared by Longhaul and Slabside: lights, latches, horns, mirrors, seats, axles, tanks.

Every function adds to a `Bag`. Positions are world positions, `n` is the outward normal of the surface
the thing sits on.
"""

import math

import bigrig_kit as K
import bigrig_skin as S
import driver
from bigrig_kit import Bag, frame, lerp, wall
from mathutils import Matrix, Vector

# Inside walls and ceiling of the cabs: light, so that driver and seats stand out behind tinted glass.
LINING = "ColorPlastic#857a69"


# ---------------------------------------------------------------------------------------------
# Hardware


def door_handle(bag, at, n, length=0.26):
    """A chrome lever on a round boss with a dark cup behind it."""
    m = wall(at, n)
    bag.prism("BlackPlastic", K.rrect(length * 0.9, 0.1, 0.05), m @ Matrix.Translation((0, 0, -0.03)), 0.036, 0.004)
    bag.lathe("Chrome", [(0.045, -0.02), (0.045, 0.02), (0.034, 0.045), (0.024, 0.05)], sides=16, m=m @ Matrix.Translation((-length * 0.36, 0, 0)))
    path = [(-length * 0.36, 0, 0.05), (-length * 0.2, 0, 0.066), (length * 0.25, -0.004, 0.062), (length * 0.5, -0.008, 0.045)]
    rings = []
    for (x, y, z), w in zip(path, (0.026, 0.03, 0.026, 0.012)):
        rings.append([m @ Vector((x, y + w * a, z + 0.016 * b)) for a, b in K.circle(1, 8)])
    bag.loft("Chrome", rings)


def hinge(bag, at, n, length=0.16, across=False):
    """A strap hinge with a visible barrel."""
    up = (0, 0, 1) if not across else (0, 1, 0)
    m = wall(at, n, up)
    h = length
    bag.box("Chrome", (0, 0, 0.002), (0.15, h, 0.02), 0.0, m=m)
    bag.cyl("Chrome", m @ Vector((0, -h * 0.55, 0.018)), m @ Vector((0, h * 0.55, 0.018)), 0.022, sides=8, bevel=0.0)
    for x in (-0.052, 0.052):
        for y in (-h * 0.3, h * 0.3):
            bag.rivet("Chrome", m @ Vector((x, y, 0.011)), n, 0.013, 0.009, 5)


def tee_latch(bag, at, n):
    """T-handle in a round dish."""
    m = wall(at, n)
    bag.lathe("Chrome", [(0.075, -0.02), (0.075, 0.012), (0.062, 0.02), (0.05, 0.006), (0, 0.004)], sides=18, m=m)
    bag.cyl("Chrome", m @ Vector((0, 0, 0)), m @ Vector((0, 0, 0.04)), 0.014, sides=8, bevel=0)
    bag.box("Chrome", (0, 0, 0.045), (0.105, 0.026, 0.022), 0.008, m=m)


def grab_rail(bag, a, b, n, r=0.02, off=0.075):
    """A chrome rail between two points of a wall, on little feet."""
    a, b, n = Vector(a), Vector(b), Vector(n)
    bag.tube("Chrome", [a - n * 0.02, a + n * off, b + n * off, b - n * 0.02], r, 8, corner=0.05)
    for p in (a, b):
        bag.lathe("Chrome", [(0.04, -0.02), (0.04, 0.012), (0.028, 0.02)], p, n, 10)


def lifting_eye(bag, at, n, size=1.0):
    """A ring bolt, its ring across the truck."""
    m = wall(at, n, (0, 1, 0)) @ Matrix.Scale(size, 4)
    bag.lathe("ZincAlloy", [(0.055, -0.02), (0.055, 0.015), (0.04, 0.03)], sides=12, m=m)
    ring = [m @ Vector((0.05 * math.cos(a), 0, 0.075 + 0.05 * math.sin(a))) for a in [math.tau * i / 14 for i in range(14)]]
    bag.tube("ZincAlloy", ring, 0.017, 6, closed=True)


def marker(bag, at, n, r=0.055, slot="SignalLens"):
    """A small bullet light: chrome base and a glowing dome."""
    m = frame(at, n)
    bag.lathe("Chrome", [(r * 1.5, -0.04), (r * 1.5, 0.008), (r * 1.25, 0.024), (r * 0.9, 0.026)], sides=16, m=m)
    bag.lathe(slot, [(r, 0.0), (r, 0.03), (r * 0.94, 0.065), (r * 0.66, 0.1), (r * 0.25, 0.118), (0, 0.12)], sides=14, m=m)


def horn(bag, foot, length, bell):
    """An air horn on two feet: trumpet forward, driver can behind."""
    x, y, z = foot
    zc = z + 0.13
    prof = [(0.0, -0.1), (0.055, -0.095), (0.07, -0.07), (0.07, -0.01), (0.05, 0.015), (0.026, 0.03), (0.028, length * 0.4)]
    prof += [(0.037, length * 0.68), (0.056, length * 0.86), (0.082, length * 0.95), (bell, length), (bell + 0.006, length + 0.008), (bell - 0.006, length + 0.012)]
    prof += [(0.07, length * 0.95), (0.03, length * 0.8), (0.0, length * 0.78)]
    bag.lathe("Chrome", prof, (x, y, zc), (0, 1, 0), 22)
    for t in (0.12, 0.62):
        r = 0.03 if t < 0.5 else 0.036
        bag.box("Chrome", (x, y + length * t, zc - 0.08), (0.05, 0.045, 0.16), 0.01)
        bag.lathe("Chrome", [(r + 0.016, -0.02), (r + 0.016, 0.02)], (x, y + length * t, zc), (0, 1, 0), 14)


def mirror_head(bag, c, w, h, slot="Chrome"):
    """A tall mirror looking backwards, in a rounded shell."""
    m = wall(c, (0, 1, 0))
    outline = K.rrect(w, h, w * 0.3, 4)
    rings = []
    for s, z in ((0.5, 0.075), (0.8, 0.066), (0.95, 0.045), (1.0, 0.015), (1.0, -0.03), (0.93, -0.036)):
        rings.append([m @ Vector((x * (1 - (1 - s) * 1.0), y * (1 - (1 - s) * w / h), z)) for x, y in outline])
    bag.loft(slot, rings)
    glass = [m @ Vector((x * 0.88, y * 0.95, -0.03)) for x, y in outline]
    back = [m @ Vector((x * 0.86, y * 0.94, -0.043)) for x, y in outline]
    bag.loft("Chrome", [glass, back])


def seat(bag, foot, w=0.74):
    """An air-ride truck seat: pedestal, cushion, tall back with bolsters, armrests, head rest."""
    x, y, z = foot
    dark, cloth = "InteriorDark", "ColorPlastic#6d3a2a"
    for i in range(4):
        bag.box(dark, (x, y + 0.02, z + 0.08 + i * 0.075), (0.46 + 0.03 * (i % 2), 0.46 + 0.03 * (i % 2), 0.05), 0.015)
    bag.box(dark, (x, y, z + 0.4), (w, 0.72, 0.07), 0.02)
    bag.box(cloth, (x, y + 0.04, z + 0.5), (w * 0.62, 0.7, 0.16), 0.055)
    for sx in (-1, 1):
        bag.box(dark, (x + sx * w * 0.4, y + 0.04, z + 0.52), (w * 0.2, 0.7, 0.2), 0.06)
    lean = (-10, 0, 0)
    bag.box(cloth, (x, y - 0.4, z + 0.93), (w * 0.62, 0.15, 0.8), 0.055, rot=lean)
    for sx in (-1, 1):
        bag.box(dark, (x + sx * w * 0.4, y - 0.38, z + 0.9), (w * 0.2, 0.2, 0.78), 0.06, rot=lean)
        bag.box(dark, (x + sx * w * 0.54, y - 0.06, z + 0.78), (0.08, 0.5, 0.08), 0.03)
    bag.box(dark, (x, y - 0.48, z + 1.42), (w * 0.5, 0.12, 0.2), 0.05, rot=lean)


def driver_at_work(bag, seat_foot, wheel, r, tilt, **look):
    """The steering wheel and the driver who holds it. `seat_foot` is the place given to `seat`."""
    steering_wheel(bag, wheel, r, tilt)
    hip = Vector(seat_foot) + Vector((0, -0.12, 0.57))
    for slot, verts, faces in driver.figure(hip=hip, **driver.at_wheel(wheel, r, tilt), **look):
        bag.add(slot, verts, faces)


def steering_wheel(bag, at, r, tilt):
    """A big thin-rimmed wheel with three chrome spokes and a horn button. `tilt` in degrees from flat."""
    m = Matrix.Translation(Vector(at)) @ Matrix.Rotation(math.radians(tilt), 4, "X")
    ring = [m @ Vector((r * math.cos(a), r * math.sin(a), 0)) for a in [math.tau * i / 22 for i in range(22)]]
    bag.tube("BlackPlastic", ring, 0.022, 6, closed=True)
    for k in range(3):
        a = math.tau * k / 3 - math.pi / 2
        bag.tube("Chrome", [m @ Vector((0.04 * math.cos(a), 0.04 * math.sin(a), -0.03)), m @ Vector((r * math.cos(a), r * math.sin(a), 0))], 0.012, 6)
    bag.lathe("Chrome", [(0.06, -0.06), (0.06, 0.0), (0.04, 0.018), (0, 0.022)], sides=16, m=m)
    bag.cyl("BlackPlastic", m @ Vector((0, 0, -0.04)), m @ Vector((0, 0, -0.62)), 0.035, sides=10)


# ---------------------------------------------------------------------------------------------
# Plates, stripes, lamps


def patch(bag, skin, corners, direction, slot, thick=0.04, radius=0.05, step=0.16):
    """A steel sheet riveted onto a panel. `corners` are projected along `direction`."""
    outline = K.fillet(corners, radius, 3)
    pts, nn = skin.trace(outline, direction, 0.25, True)
    center = sum(pts, Vector((0, 0, 0))) / len(pts)

    def ring(pull, height):
        return [p + (center - p).normalized() * pull + n * height for p, n in zip(pts, nn)]

    bag.loft(slot, [ring(0, -0.02), ring(0, thick - 0.012), ring(0.014, thick)])
    S.rivet_line(bag, "ZincAlloy", ring(0.065, thick - 0.004), nn, step, closed=True, r=0.03, h=0.022)


def hazard(bag, skin, a, b, z, half, direction, color, pitch=0.24):
    """Slanting warning stripes on a dark surface, from `a` to `b` along it, `half` high on both sides of z."""
    d = Vector(direction)
    along = Vector((1, 0, 0)) if abs(d.y) > 0.5 else Vector((0, 1, 0))
    count = max(1, round((b - a - half * 2) / pitch))
    w = (b - a - half * 2) / (count - 0.45)  # the last stripe ends where the band ends
    for i in range(count):
        s = a + w * i
        quad = [(s, -half), (s + w * 0.55, -half), (s + w * 0.55 + half * 2, half), (s + half * 2, half)]
        hits = [skin.cast(along * t + Vector((0, 0, z + u)) - d * 9, d) or skin.near(along * t + Vector((0, 0, z + u)) - d * 9)[:2] for t, u in quad]
        bag.loft(color, [[p - n * 0.012 for p, n in hits], [p + n * 0.012 for p, n in hits]])


def lamp_bowl(bag, m, r, deep, sides=26):
    """The inside of a headlamp: a polished bowl with the burning lens at its bottom and, in big lamps, a
    cap in front of the bulb, so that the lamp has depth when it is on and when it is off. `r` is the
    opening. Keep `deep` below 0.45 r: a deeper bowl mirrors nothing but the lens and turns into a flat
    white disc."""
    front = [(r, 0.0), (r * 0.95, -deep * 0.3), (r * 0.83, -deep * 0.66), (r * 0.66, -deep * 0.94)]
    back = [(r * 0.5, -deep * 1.05), (r * 0.86, -deep * 0.66 - 0.03), (r + 0.004, -0.02)]
    bag.lathe("Chrome", front + back, sides=sides, loop=True, m=m)
    lens = [(0.0, -deep * 1.02), (r * 0.62, -deep * 1.02), (r * 0.62, -deep * 0.8), (r * 0.54, -deep * 0.52), (r * 0.32, -deep * 0.32), (0.0, -deep * 0.25)]
    bag.lathe("HeadlightLens", lens, sides=sides, m=m)
    if r > 0.2:
        bag.lathe("Chrome", [(r * 0.2, -deep * 0.4), (r * 0.2, -deep * 0.2), (r * 0.12, -deep * 0.08), (0.0, -deep * 0.04)], sides=12, m=m)


def dome_light(bag, skin, x, y, thick, wide=0.62):
    """A warm lamp under the ceiling of a cab: without it nobody sees the driver through tinted glass."""
    at, n = skin.cast((x, y, 9), (0, 0, -1))
    m = frame(at - n * thick, -n, (1, 0, 0))
    bag.prism("BlackPlastic", K.rrect(wide + 0.07, 0.17, 0.04, 2), m @ Matrix.Translation((0, 0, -0.02)), 0.05, 0.01)
    bag.prism("ColorGlow#ffd7a4", K.rrect(wide, 0.1, 0.03, 2), m @ Matrix.Translation((0, 0, 0.01)), 0.035, 0.008)


def blackout_lamp(bag, at, r):
    """A round work lamp on a swivel foot with a black-out cover: light comes only from a slit under a
    small hood. Four open floods would blind the camera and lay a haze over the whole truck."""
    m = wall(at, (0, 1, 0))
    bag.lathe("BlackPlastic", [(0.0, -0.17), (r * 0.5, -0.165), (r * 0.85, -0.1), (r, -0.02), (r, 0.05), (r - 0.018, 0.058), (r - 0.024, 0.044), (0.0, 0.044)], sides=24, m=m)
    bag.lathe("Gunmetal", [(r - 0.03, 0.03), (r - 0.03, 0.05), (r * 0.6, 0.066), (0.0, 0.07)], sides=24, m=m)
    wide = r * 0.62
    bag.prism("InteriorDark", K.rrect(wide * 2 + 0.03, 0.062, 0.03, 2), m @ Matrix.Translation((0, 0, 0.05)), 0.026, 0.005)
    bag.prism("HeadlightLens", K.rrect(wide * 2, 0.034, 0.016, 2), m @ Matrix.Translation((0, 0, 0.06)), 0.022, 0.005)
    # the hood: a strip bent over the slit
    arc = [Vector((wide * 1.14 * math.cos(q), 0.012 + 0.052 * math.sin(q), 0.05)) for q in [math.pi * i / 8 for i in range(9)]]
    out = [Vector((q.x * 1.04, q.y + 0.012, 0.05)) for q in arc]
    front = [Vector((q.x, q.y + 0.006, 0.118 - 0.03 * abs(q.x) / wide)) for q in out]
    bag.loft("BlackPlastic", [[m @ p for p in (a, b, c, d)] for a, b, c, d in zip(arc, out, front, [Vector((p.x * 0.97, p.y - 0.012, f.z)) for p, f in zip(arc, front)])])
    bag.box("ZincAlloy", Vector(at) + Vector((0, -0.08, -r - 0.08)), (0.07, 0.07, 0.2), 0.012)


def whip(length, color):
    """A whip aerial, modelled upwards from its foot: base, spring, rod and a coloured bead."""
    bag = Bag()
    bag.cyl("BlackPlastic", (0, 0, -0.03), (0, 0, 0.05), 0.045, sides=9, bevel=0.0)
    spring = [(0.0, 0.05), (0.03, 0.05), (0.022, 0.07), (0.03, 0.09), (0.022, 0.11), (0.03, 0.13), (0.018, 0.17), (0.0, 0.17)]
    bag.lathe("ZincAlloy", spring, sides=7)
    bag.tube("BlackPlastic", [(0, 0, 0.15), (0, 0, length)], 0.016, 5, taper=0.8)
    bag.ball(color, (0, 0, length), 0.045, 8, 5)
    return bag


# ---------------------------------------------------------------------------------------------
# The gun's place


def gun_collar(bag, mount, slot, post_x, post_y, floor):
    """The turret ring (diameter 1.25) on a bolted cone, carried by four posts that stand on `floor`."""
    p, z = mount, mount.z
    cone = [(0.45, z - 0.2), (0.86, z - 0.24), (0.86, z - 0.2), (0.72, z - 0.1), (0.655, z - 0.065), (0.6, z - 0.06), (0.45, z - 0.06)]
    bag.lathe(slot, cone, (p.x, p.y, 0), sides=40, loop=True)
    ring = [(0.42, z - 0.075), (0.62, z - 0.075), (0.635, z - 0.06), (0.635, z - 0.015), (0.62, z), (0.44, z), (0.42, z - 0.02)]
    bag.lathe("BrushedSteel", ring, (p.x, p.y, 0), sides=40, loop=True)
    bag.lathe("InteriorDark", [(0, z - 0.17), (0.43, z - 0.17), (0.43, z - 0.13), (0, z - 0.13)], (p.x, p.y, 0), sides=24)
    for i in range(12):
        a = math.tau * (i + 0.5) / 12
        bag.bolt("ZincAlloy", (p.x + 0.79 * math.cos(a), p.y + 0.79 * math.sin(a), z - 0.15), (0.71 * math.cos(a), 0.71 * math.sin(a), 1), 0.032, 0.03)
    for i in range(20):
        a = math.tau * i / 20
        bag.box("Gunmetal", (0.425, 0, z - 0.04), (0.03, 0.055, 0.07), 0.0, m=Matrix.Translation((p.x, p.y, 0)) @ Matrix.Rotation(a, 4, "Z"))
    for sx in (-1, 1):
        for sy in (-1, 1):
            y = p.y + sy * post_y
            bag.tube("BlackPlastic", [(sx * post_x * 0.3, y, z - 0.25), (sx * post_x, y, z - 0.32), (sx * post_x, y, floor)], 0.05, 10, corner=0.15)
        bag.tube("BlackPlastic", [(sx * post_x, p.y - post_y, z - 0.55), (sx * post_x, p.y + post_y, z - 0.55)], 0.04, 10)


# ---------------------------------------------------------------------------------------------
# The maker's mark


def badge(bag, m, r):
    """Maker's badge: a hexagon nut around the spiral of a snail's house. `m` looks along its Z axis."""
    six = [(r * math.cos(math.tau * i / 6 + math.pi / 6), r * math.sin(math.tau * i / 6 + math.pi / 6)) for i in range(6)]
    bag.prism("Chrome", K.fillet(six, r * 0.12, 2), m, 0.05, 0.012)
    bag.prism("TrimPaint", K.circle(r * 0.72, 20), m @ Matrix.Translation((0, 0, 0.03)), 0.028, 0.004)
    path = []
    for i in range(26):
        t = i / 25
        a = -math.pi * 0.5 + t * 2.1 * math.tau
        q = r * 0.56 * (1 - t) ** 0.9 + r * 0.05
        path.append(m @ Vector((q * math.cos(a), q * math.sin(a), 0.062)))
    path.insert(0, m @ Vector((r * 0.58, -r * 0.62, 0.062)))
    bag.tube("Chrome", path, r * 0.085, 6)


def snail(bag, slot, m, size):
    """A snail about `size` long that looks along local +Y, standing on local z = 0."""
    s = size
    foot = []
    for t, w, h in ((-0.62, 0.02, 0.02), (-0.5, 0.07, 0.05), (-0.25, 0.11, 0.08), (0.1, 0.125, 0.11), (0.38, 0.115, 0.13), (0.52, 0.1, 0.2)):
        foot.append([m @ Vector((x * s, t * s, max(0.0, q) * s)) for x, q in _dome(w, h)])
    for t, up, w, h in ((0.6, 0.06, 0.09, 0.22), (0.66, 0.16, 0.085, 0.2), (0.74, 0.24, 0.075, 0.13), (0.8, 0.27, 0.03, 0.05)):
        foot.append([m @ Vector((x * s, t * s, (q + up) * s)) for x, q in _dome(w, h)])
    bag.loft(slot, foot)
    # the house: a tapering spiral tube
    path, radii = [], []
    turns = 2.35
    for i in range(44):
        t = i / 43
        a = -math.pi / 2 - t * turns * math.tau
        r = 0.36 * (1 - t) ** 0.85 + 0.015
        path.append(Vector((0.0, -0.08 + r * math.cos(a) * 0.95 - 0.03 * t, 0.42 + r * math.sin(a) + 0.02 * t)))
        radii.append(0.205 * (1 - t) ** 0.8 + 0.035)
    cross = K.transported(path)
    rings = []
    for p, (a, b), r in zip(path, cross, radii):
        rings.append([m @ ((p + (a * math.cos(math.tau * j / 10) + b * math.sin(math.tau * j / 10)) * r) * s) for j in range(10)])
    bag.loft(slot, rings)
    for sx in (-1, 1):
        base, tip = Vector((sx * 0.045, 0.74, 0.36)) * s, Vector((sx * 0.1, 0.86, 0.6)) * s
        bag.tube(slot, [m @ base, m @ tip], 0.016 * s, 6)
        bag.ball(slot, m @ tip, 0.034 * s, 8, 6)


def _dome(w, h, n=8):
    """Half-round cross-section standing on the ground."""
    return [(w * math.cos(math.pi * i / n), h * math.sin(math.pi * i / n)) for i in range(n + 1)] + [(-w * 0.5, 0.0), (w * 0.5, 0.0)]
