# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Fittings both crawlers share: weapon ring, seat, driver, steering wheel, antenna, number plate, lamps, spare wheel."""

import math

import numpy as np
from mathutils import Vector

import driver
import sculpt as sd
from crawler_kit import Kit, frame
from lettering import strokes


def weapon_ring(at, scale, feet=4, riser=0.0):
    """Turret ring on a braced plate. The main weapon stands on its flat top, which is at `at`.

    `riser` is the height of a drum under the ring that lifts the weapon over a loaded roof."""
    x, y, z = at
    k = Kit()
    r = 0.5 * scale
    k.lathe([(r - 0.12, -0.12), (r + 0.06, -0.12), (r + 0.06, -0.07), (r, -0.05), (r, -0.012), (r - 0.012, 0.0), (r - 0.1, 0.0),
             (r - 0.12, -0.012)], "BrushedSteel", at, "Z", sides=40, cap=False)
    k.lathe([(r - 0.115, -0.1), (r - 0.115, -0.03), (0, -0.03)], "Gunmetal", at, "Z", sides=32)
    k.bolts([(x + (r - 0.05) * math.cos(a), y + (r - 0.05) * math.sin(a), z) for a in np.arange(12) * math.tau / 12 + 0.26], "Z", 0.02,
            washer=False)
    if riser:
        k.lathe([(r + 0.05, -0.13 - riser), (r + 0.05, -0.1 - riser), (r - 0.03, -0.075 - riser), (r - 0.03, -0.1)], "BlackPlastic", at, "Z", sides=32,
                cap=False)
        z -= riser
    for i in range(feet):
        a = math.tau * i / feet + math.pi / 4
        c, s = math.cos(a), math.sin(a)
        k.box((x + c * (r + 0.14), y + s * (r + 0.14), z - 0.1), (0.24, 0.16, 0.05), "BrushedSteel", bevel=0.012,
              turn=(0, 7, math.degrees(a)))
        k.bolts([(x + c * (r + 0.2) - s * d, y + s * (r + 0.2) + c * d, z - 0.08) for d in (-0.045, 0.045)], "Z", 0.024, washer=False)
    return k


def seat(color, floor):
    """A bucket seat with bolsters, centred on x = 0, `floor` is the height of its feet."""
    up = floor - 2.24

    def f(x, y, z):
        ax, z = np.abs(x), z - up
        cushion = sd.box(x, y, z, (0, -0.22, 2.52), (0.56, 0.6, 0.18), 0.07)
        side = sd.rod(ax, y, z, (0.25, 0.06, 2.6), (0.25, -0.42, 2.6), 0.075)
        t = (z - 2.6) * 0.2
        rest = sd.box(x, y + t, z, (0, -0.52, 2.98), (0.52, 0.15, 0.86), 0.07)
        wing = sd.rod(ax, y + t, z, (0.24, -0.46, 2.7), (0.21, -0.46, 3.2), 0.07)
        head = sd.box(x, y + t, z, (0, -0.52, 3.42), (0.3, 0.12, 0.2), 0.05)
        f = sd.blend(cushion, side, 0.05)
        f = sd.blend(f, sd.blend(rest, wing, 0.06), 0.05)
        f = sd.blend(f, head, 0.04)
        for k in range(4):
            seam = np.maximum(np.abs(z - 2.78 - 0.12 * k) - 0.012, np.maximum(ax - 0.17, -(y + t + 0.47)))
            f = sd.cut(f, np.maximum(seam, y + t + 0.4), 0.015)
        return f

    return sd.carve(f, (-0.4, -0.8, 2.35 + up), (0.4, 0.25, 3.6 + up), "ColorPlastic", color, triangles=1200, h=0.016, label="seat")


def harness(k, x, floor, color):
    """Four-point belts lying on an empty seat that stands on `floor`."""
    up = floor - 2.24
    for s in (-1, 1):
        k.ribbon([(x + s * 0.11, -0.66, 3.3 + up), (x + s * 0.11, -0.53, 3.28 + up), (x + s * 0.09, -0.42, 2.8 + up), (x + s * 0.03, -0.32, 2.64 + up)],
                 0.055, 0.014, "ColorPlastic", color, radius=0.05)
    k.box((x, -0.3, 2.66 + up), (0.1, 0.05, 0.06), "Chrome", bevel=0.012, turn=(-30, 0, 0))


RIM = 0.21     # radius of the steering wheels


def seated_driver(k, x, floor, hub, tilt, **look):
    """The toy driver of all shells, on the seat at `x` that stands on `floor`, both hands on the wheel."""
    for slot, verts, faces in driver.figure(hip=(x, -0.28, floor + 0.36), lean=8.0, **driver.at_wheel(hub, RIM, tilt, up=17.0), **look):
        kind, _, color = slot.partition("#")
        k.closed(kind, "#" + color if color else None, verts, faces)


def steering_wheel(k, hub, tilt, r=RIM):
    """Three spokes, a thick rim and a horn button. `tilt` is 0 for a wheel that lies flat, 90 for an upright one."""
    hub, side, t = Vector(hub), Vector((1, 0, 0)), math.radians(tilt)
    d = Vector((0, -math.sin(t), math.cos(t)))
    up = d.cross(side)
    point = lambda a, q: hub + side * (q * math.cos(a)) + up * (q * math.sin(a))  # noqa: E731
    k.tube([point(math.tau * i / 20, r) for i in range(20)], 0.026, "BlackPlastic", sides=8, closed=True)
    for a in (0.5, math.pi - 0.5, -math.pi / 2):
        k.rod(hub, point(a, r - 0.01), 0.014, "Chrome", sides=6)
    k.lathe([(0.055, -0.02), (0.055, 0.02), (0.03, 0.035), (0, 0.035)], "TrimPaint", hub, d, sides=14)


def antenna(model, name, at, high=1.7, flag=None):
    """A whip on a spring foot; the game lets it sway around its foot. `flag` is a colour or None."""
    k = Kit()
    x, y, z = at
    k.lathe([(0.055, -0.03), (0.055, 0.02), (0.036, 0.035), (0.036, 0.05)], "Chrome", at, "Z", sides=14)
    k.spring((x, y, z + 0.04), (x, y, z + 0.2), 0.03, 0.011, 5, "BrushedSteel", sides=4, per_turn=8)
    k.rod((x, y, z + 0.2), (x, y, z + 0.27), 0.024, "Chrome", sides=10, edge=0.006)
    k.tube([(x, y, z), (x, y - 0.02, z + high * 0.6), (x, y - 0.05, z + high)], 0.016, "BlackPlastic", sides=6, r_end=0.016, far=True)
    k.ball((x, y - 0.05, z + high + 0.02), 0.034, "ColorPlastic" if flag else "Chrome", sides=10)
    if flag:
        rows = []
        for i in range(5):
            t = i / 4
            wave = 0.03 * math.sin(t * 5.0)
            tall = 0.13 * (1 - 0.72 * t)
            yy = y - 0.05 - 0.38 * t
            rows.append([(x + wave - 0.016, yy, z + high - 0.16 - tall), (x + wave + 0.016, yy, z + high - 0.16 - tall),
                         (x + wave + 0.016, yy, z + high - 0.16 + tall), (x + wave - 0.016, yy, z + high - 0.16 + tall)])
        k.loft(rows, "ColorPlastic", flag)
    model.node(name, [k], origin=at)


def number_plate(k, at, facing, text="RB 64", size=(0.36, 0.17)):
    """Licence plate with raised characters. `facing` is 1 at the nose and -1 at the tail."""
    x, y, z = at
    k.box(at, (size[0], 0.025, size[1]), "TrimPaint", bevel=0.008)
    lines = strokes(text, 1.0)
    high = min(size[1] * 0.55, size[0] * 0.8 / (2 * max(u for line in lines for u, _ in line)))
    for line in lines:
        k.tube([(x - facing * u * high, y + facing * 0.013, z + v * high) for u, v in line], 0.0085, "BlackPlastic", sides=4)


def lamp(k, at, axis="Y", r=0.145, shell="Chrome", cover=None, stem=True):
    """A round work lamp; with `cover` a coloured plastic cap with a raised cross is clipped on."""
    d = Vector((0, 1, 0)) if axis == "Y" else Vector(axis).normalized()
    p = Vector(at)
    k.lathe([(0.0, -0.2), (r * 0.5, -0.19), (r * 0.85, -0.11), (r, 0.0), (r + 0.012, 0.02), (r + 0.012, 0.045), (r * 0.94, 0.05)], shell,
            p, d, sides=22)
    if cover:
        k.lathe([(r * 0.94, 0.03), (r * 0.94, 0.062), (r * 0.8, 0.078), (0, 0.082)], "ColorPlastic", p, d, color=cover, sides=22, far=True)
        for turn in (45, -45):
            k.box(p + d * 0.082, (r * 1.5, 0.014, 0.032), "BlackPlastic", bevel=0.004, turn=(0, turn, 0))
    else:
        k.lathe([(r * 0.92, 0.03), (r * 0.9, 0.05), (r * 0.6, 0.066), (0, 0.075)], "HeadlightLens", p, d, sides=22)
    if stem:
        foot = p - d * 0.06
        k.rod(foot - Vector((0, 0, r + 0.1)), foot - Vector((0, 0, r - 0.03)), 0.022, "Gunmetal", sides=8)


def headlamp_lens(k, at, r, bulge=0.035):
    """Round glass with upright ribs, facing +Y; `at` is the middle of its rim. The left one is its mirror image."""
    x, y, z = at
    ball = (r * r + bulge * bulge) / (2 * bulge)  # radius of the sphere the glass is a cap of
    rise = lambda q: math.sqrt(max(ball * ball - q * q, 0.0)) - ball + bulge  # noqa: E731
    k.lathe([(r, -0.03)] + [(r * t, rise(r * t)) for t in (1.0, 0.8, 0.55, 0.28)] + [(0, bulge)], "HeadlightLens", at, "Y", sides=26, sym=True)
    for i in range(-3, 4):
        u = i * r * 0.26
        half = math.sqrt((r * 0.93) ** 2 - u * u)
        k.tube([(x + u, y + rise(math.hypot(u, half * t)) - 0.001, z + half * t) for t in (-1.0, -0.4, 0.4, 1.0)], 0.0075, "HeadlightLens",
               sides=4, sym=True)


def spare(k, at, r, width, axis="Z"):
    """A spare wheel: knobbly tyre on a dished steel rim. `axis` points at the outside of the wheel."""
    w = width / 2
    wheel = Kit()
    wheel.lathe([(r * 0.6, -w * 0.8), (r * 0.72, -w), (r * 0.9, -w), (r * 0.955, -w * 0.72), (r * 0.955, w * 0.72), (r * 0.9, w),
                 (r * 0.72, w), (r * 0.6, w * 0.8)], "TireRubber", sides=36, cap=False)
    count = 13
    for i in range(count):
        a = math.tau * i / count
        for side in (-1, 1):
            b = a + side * math.tau / count / 4
            wheel.box((r * 0.955 * math.cos(b), r * 0.955 * math.sin(b), side * w * 0.5), (r * 0.09, r * 0.21, w * 0.9), "TireRubber",
                      bevel=0.022, turn=(0, 0, math.degrees(b)))
    wheel.lathe([(r * 0.61, -w * 0.8), (r * 0.56, -w * 0.7), (r * 0.54, w * 0.0), (r * 0.5, w * 0.25), (r * 0.36, w * 0.12), (r * 0.27, w * 0.45),
                 (r * 0.12, w * 0.5), (r * 0.12, w * 0.3), (0, w * 0.3)], "BrushedSteel", sides=30, cap=False)
    wheel.lathe([(r * 0.61, w * 0.8), (r * 0.56, w * 0.74), (r * 0.52, w * 0.2)][::-1], "BrushedSteel", sides=30, cap=False)
    wheel.lathe([(r * 0.62, w * 0.72), (r * 0.625, w * 0.9), (r * 0.57, w * 0.92), (r * 0.555, w * 0.74)][::-1], "ZincAlloy", sides=30, cap=False)
    wheel.bolts([(r * 0.36 * math.cos(a), r * 0.36 * math.sin(a), w * 0.17) for a in np.arange(6) * math.tau / 6], "Z", 0.028, washer=False)
    k.add(wheel, frame(at, axis))
