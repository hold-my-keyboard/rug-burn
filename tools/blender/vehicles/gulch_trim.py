# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Big Gulch: chrome and lamps. Grille, headlights, bumpers, mirrors, handles, weapon ring, visor."""

import math

import numpy as np

import gulch_shape as g
import sculpt as sd
from crawler_fittings import headlamp_lens, number_plate, weapon_ring
from crawler_kit import Kit

GRILLE_Z = 2.74
LAMP = (1.05, 2.72)
FACE = "Chrome"


def _mask(x, z):
    """Outline of the grille opening in the face."""
    return sd.rect(np.abs(x), z, (0.0, GRILLE_Z), (2.5, 0.52), 0.22)


def grille():
    def surround(x, y, z):
        """A rolled chrome frame with a flat inner lip that reaches back into the opening."""
        d, depth = _mask(x, z), g.nose(x, y, z)
        ring = np.sqrt(d * d + depth * depth) - 0.05
        lip = sd.both(np.abs(d + 0.012) - 0.014, np.abs(depth + 0.07) - 0.07, 0.008)
        return sd.join(ring, lip, 0.02)

    def bars(x, y, z):
        ax = np.abs(x)
        depth = g.nose(x, y, z)
        f = None
        for z0 in (2.565, 2.6825, 2.8, 2.9175):
            bar = sd.rect(depth, z, (-0.075, z0), (0.1, 0.042), 0.018)
            f = bar if f is None else np.minimum(f, bar)
        post = np.maximum(sd.rect(depth, ax, (-0.09, 0.0), (0.09, 0.26), 0.02), np.abs(z - GRILLE_Z) - 0.24)
        f = sd.join(f, post, 0.015)
        return np.maximum(f, np.maximum(ax - 0.8, _mask(x, z)))

    def tray(x, y, z):
        depth = g.nose(x, y, z)
        back = np.abs(depth + 0.17) - 0.02
        rim = np.abs(_mask(x, z) + 0.005) - 0.02
        return sd.join(np.maximum(back, _mask(x, z) - 0.01), np.maximum(rim, np.maximum(depth + 0.03, -depth - 0.19)), 0.03)

    def bezel(x, y, z):
        ax = np.abs(x)
        r = np.sqrt((ax - LAMP[0]) ** 2 + (z - LAMP[1]) ** 2)
        # Lamp bowl: thick outer rim, dished inside.
        f = np.maximum(r - 0.21, np.abs(y - 3.36) - 0.115)
        f = sd.both(f, 0.0 - (r - 0.165), 0.02)
        bowl = np.maximum(np.abs(np.sqrt(r * r + (y - 3.56) ** 2) - 0.27) - 0.014, np.maximum(r - 0.18, y - 3.45))
        return sd.join(f, bowl, 0.01)

    lo, hi = (-1.4, 2.95, 2.35), (1.4, 3.62, 3.12)
    k = Kit()
    # Emblem: a gulch, two cliffs with the river between them.
    y = 3.445
    k.lathe([(0.15, 0), (0.15, 0.025), (0.135, 0.04), (0.125, 0.03), (0, 0.03)], FACE, (0, y - 0.03, GRILLE_Z), "Y", sides=24)
    for s in (-1, 1):
        k.plate([(0.018, 0.085), (0.105, 0.05), (0.085, -0.06), (0.03, -0.1), (0.045, -0.02)], 0.025, "TrimPaint",
                (0, y + 0.01, GRILLE_Z), u=(s, 0, 0), v="Z", bevel=0.006)
    # Black apron with cooling slots under the grille, and amber marker lamps on it.
    slot = [(-0.035, -0.05), (0.035, -0.05), (0.035, 0.05), (-0.035, 0.05)]
    k.plate([(-0.86, 0.1), (0.86, 0.1), (0.74, -0.09), (-0.74, -0.09)], 0.03, "BlackPlastic", (0, 3.29, 2.42), u="-X", v=(0, 0.2, 0.98),
            holes=[[(p[0] + x, p[1]) for p in slot] for x in (-0.3, -0.2, -0.1, 0.0, 0.1, 0.2, 0.3)])
    for s in (-1, 1):
        k.box((s * 0.56, 3.305, 2.42), (0.24, 0.05, 0.085), FACE, bevel=0.015, turn=(-12, 0, 0))
        k.box((s * 0.56, 3.33, 2.42), (0.2, 0.03, 0.05), "SignalLens", bevel=0.01, turn=(-12, 0, 0))
    headlamp_lens(k, (LAMP[0], 3.45, LAMP[1]), 0.165)
    return [sd.carve(surround, lo, hi, FACE, triangles=2300, h=0.011, label="grille frame"),
            sd.carve(bars, lo, hi, FACE, triangles=1100, h=0.0125, label="grille bars"),
            sd.carve(tray, lo, hi, "BlackPlastic", triangles=500, h=0.0125, label="grille tray"),
            sd.carve(bezel, lo, hi, FACE, triangles=1100, h=0.011, label="lamp bowls"), k]


def _blade(x, y, z, front, half):
    """Pressed chrome bumper blade with rolled edges and a raised middle rib."""
    s = 1 if front else -1
    ax = np.abs(x)
    v = s * y
    wrap = 0.05 * (x / half) ** 2 + 0.16 * sd.ramp(half - 0.22, half + 0.05, ax)
    d = v - (3.575 - wrap)
    skin = np.abs(d + 0.02) - 0.02
    f = sd.both(skin, sd.rect(ax, z, (0, 2.12), (2 * half, 0.36), 0.12), 0.015)
    rib = sd.both(np.abs(d - 0.0) - 0.03, sd.rect(ax, z, (0, 2.12), (2 * half - 0.16, 0.1), 0.05), 0.02)
    f = sd.join(f, rib, 0.02)
    flange = sd.both(np.abs(np.abs(z - 2.12) - 0.165) - 0.018, np.abs(d + 0.07) - 0.08, 0.012)
    flange = np.maximum(flange, ax - half + 0.12)
    return sd.join(f, flange, 0.02)


def front_bumper():
    parts = [sd.carve(lambda x, y, z: _blade(x, y, z, True, 1.06), (-1.3, 3.2, 1.85), (1.3, 3.75, 2.4), FACE, triangles=1900, h=0.0115,
                      label="front bumper")]
    k = Kit()
    # Mounting plate for rams and coils at the hardpoint, with its bolts; tow hooks; brackets to the frame.
    k.plate([(-0.26, -0.13), (0.26, -0.13), (0.3, 0.0), (0.26, 0.13), (-0.26, 0.13), (-0.3, 0.0)], 0.05, "BrushedSteel",
            (0, 3.61, 2.05), u="-X", v="Z")
    k.bolts([(sx * 0.2, 3.632, 2.05 + sz * 0.075) for sx in (-1, 1) for sz in (-1, 1)], "Y", 0.034)
    for s in (-1, 1):
        k.box((s * 0.5, 3.45, 2.14), (0.16, 0.2, 0.2), "Gunmetal", bevel=0.015)
        # Forged hook: bolted on under the bumper, its open end stops short of the chrome.
        hook = [(3.36, 1.885), (3.62, 1.885), (3.7, 1.93), (3.7, 2.02), (3.635, 2.055)]
        k.tube([(s * 0.78, *p) for p in hook], 0.034, "ColorPlastic", "#ff5a14", radius=0.05, sides=10)
        k.ball((s * 0.78, *hook[-1]), 0.036, "ColorPlastic", "#ff5a14", sides=10)
        k.box((s * 0.78, 3.4, 1.915), (0.13, 0.17, 0.075), "Gunmetal", bevel=0.014)
        k.bolts([(s * 0.78 + dx, 3.4, 1.878) for dx in (-0.045, 0.045)], "-Z", 0.022, washer=False)
    return parts + [k]


def rear_bumper():
    parts = [sd.carve(lambda x, y, z: _blade(x, y, z, False, 1.12), (-1.3, -3.75, 1.85), (1.3, -3.2, 2.4), FACE, triangles=1900,
                      h=0.0115, label="rear bumper")]
    k = Kit()
    # Tread plate on top, receiver with drawbar pin and ball at the hardpoint, number plate.
    k.box((0, -3.44, 2.305), (1.7, 0.2, 0.03), "BlackPlastic", bevel=0.01)
    for i in range(17):
        k.box((-0.8 + i * 0.1, -3.44, 2.322), (0.07, 0.02, 0.016), "BlackPlastic", bevel=0, turn=(0, 0, 35 if i % 2 else -35))
    k.box((0, -3.5, 2.05), (0.22, 0.34, 0.2), "Gunmetal", bevel=0.02)
    k.box((0, -3.66, 2.05), (0.13, 0.1, 0.12), "BrushedSteel", bevel=0.015)
    k.rod((-0.16, -3.6, 2.05), (0.16, -3.6, 2.05), 0.022, "BrushedSteel", sides=8)
    for s in (-1, 1):
        k.box((s * 0.5, -3.45, 2.12), (0.16, 0.2, 0.2), "Gunmetal", bevel=0.015)
        k.rod((s * 0.36, -3.63, 1.98), (s * 0.36, -3.55, 1.98), 0.05, "Gunmetal", sides=12)
        k.tube([(s * 0.36 + 0.055 * math.cos(a), -3.66, 1.96 + 0.055 * math.sin(a)) for a in np.arange(12) * math.tau / 12], 0.018,
               "ColorPlastic", "#ff5a14", sides=8, closed=True)
    number_plate(k, (0.72, -3.605, 2.12), -1)
    return parts + [k]


def tail_lamps():
    """Bullet lamps in chrome cups on the corner posts."""
    k = Kit()
    for s in (-1, 1):
        x = s * 1.17
        k.lathe([(0.125, -0.04), (0.125, 0.045), (0.1, 0.07), (0.085, 0.04), (0, 0.03)], FACE, (x, -3.385, 2.7), "-Y", sides=26)
        k.lathe([(0.084, 0.03), (0.084, 0.07), (0.066, 0.1), (0.035, 0.122), (0, 0.13)], "TaillightLens", (x, -3.385, 2.7), "-Y", sides=22)
        k.lathe([(0.07, -0.04), (0.07, 0.035), (0.055, 0.05), (0, 0.055)], "SignalLens", (x, -3.385, 2.93), "-Y", sides=18)
        k.lathe([(0.085, -0.04), (0.085, 0.03), (0.07, 0.04)], FACE, (x, -3.385, 2.93), "-Y", sides=18, cap=False)
    k.box((0, -3.45, 3.12), (0.42, 0.05, 0.075), FACE, bevel=0.018)
    k.box((0, -3.475, 3.115), (0.3, 0.03, 0.03), "BlackPlastic", bevel=0.008)
    return k


def brightwork():
    """Mirrors, handles, wipers, fuel cap, cowl vents, hood pins, drip rails."""
    k = Kit()
    for s in (-1, 1):
        # West-coast mirror on two arms.
        k.tube([(s * 1.21, 0.9, 3.45), (s * 1.5, 0.93, 3.5), (s * 1.5, 0.93, 3.88), (s * 1.12, 0.84, 3.88)], 0.02, FACE, radius=0.06, sides=8)
        k.box((s * 1.51, 0.91, 3.69), (0.2, 0.05, 0.32), FACE, bevel=0.02, turn=(0, 0, s * 8))
        k.box((s * 1.51, 0.884, 3.69), (0.16, 0.012, 0.27), "WindowTint", bevel=0.004, turn=(0, 0, s * 8))
        # Door handle with a push button on a scalloped plate.
        x = 1.352
        k.box((s * x, -0.55, 3.0), (0.03, 0.26, 0.085), FACE, bevel=0.012)
        k.box((s * (x + 0.045), -0.55, 3.0), (0.03, 0.22, 0.038), FACE, bevel=0.012)
        for dy in (-0.09, 0.09):
            k.box((s * (x + 0.025), -0.55 + dy, 3.0), (0.05, 0.035, 0.03), FACE, bevel=0.008)
        # Drip rail along the door top.
        k.tube([(s * 1.12, -0.9, 3.86), (s * 1.09, -0.76, 4.01), (s * 1.08, 0.66, 4.01), (s * 1.17, 1.02, 3.66), (s * 1.225, 1.24, 3.4)],
               0.02, FACE, radius=0.12, sides=8)
        # Hinges.
        for z in (2.42, 3.0):
            k.rod((s * 1.358, 1.035, z - 0.06), (s * 1.358, 1.035, z + 0.06), 0.022, FACE, sides=10, edge=0.006)
        # Wipers, parked towards the middle.
        base = (s * 0.62, 1.36, 3.555)
        tip = (s * 0.12, 1.36, 3.66)
        k.rod(base, (base[0], base[1] + 0.02, base[2] + 0.03), 0.03, FACE, sides=10)
        k.tube([(base[0], base[1] + 0.02, base[2] + 0.03), tip], 0.01, FACE, sides=6)
        k.box(((base[0] + tip[0]) / 2 - s * 0.04, 1.355, 3.625), (0.46, 0.02, 0.022), "BlackPlastic", bevel=0.005, turn=(0, s * 11.5, 0))
    # Fuel cap behind the driver's door.
    k.lathe([(0.085, 0), (0.085, 0.03), (0.06, 0.05), (0.055, 0.04), (0, 0.04)], FACE, (-1.35, -0.93, 2.88), "-X", sides=20)
    k.box((-1.398, -0.93, 2.88), (0.02, 0.1, 0.022), FACE, bevel=0.006)
    # Hood pins with their lanyards.
    for s in (-1, 1):
        k.lathe([(0.055, -0.03), (0.055, 0.0), (0.02, 0.006), (0.02, 0.05), (0, 0.055)], FACE, (s * 0.66, 3.14, 3.395), "Z", sides=14)
        k.rod((s * 0.66 - 0.05, 3.14, 3.425), (s * 0.66 + 0.05, 3.14, 3.425), 0.008, FACE, sides=6)
    return k


def visor():
    """Sun visor over the windscreen, in the accent colour."""

    def f(x, y, z):
        lid = np.abs(z - (4.15 - 0.055 * x * x - 0.17 * np.maximum(y - 0.72, 0) - 0.16 * np.maximum(y - 0.72, 0) ** 2)) - 0.02
        plan = np.maximum(np.maximum(0.7 - y, y - (1.27 - 0.13 * x * x)), np.abs(x) - 1.0)
        f = sd.both(lid, plan, 0.014)
        rim = np.sqrt((y - (1.27 - 0.13 * x * x)) ** 2 + (z - (4.15 - 0.055 * x * x - 0.17 * 0.5 - 0.16 * 0.25)) ** 2) - 0.028
        f = sd.join(f, np.maximum(rim, np.abs(x) - 0.97), 0.015)
        rib = np.maximum(np.maximum(np.abs(np.abs(x) - 0.33) - 0.012, np.abs(lid) - 0.012), plan + 0.04)
        return sd.join(f, rib, 0.012)

    return sd.carve(f, (-1.1, 0.6, 3.8), (1.1, 1.4, 4.3), "TrimPaint", triangles=800, h=0.0125, label="visor")


def build():
    return [*grille(), tail_lamps(), brightwork(), visor(), weapon_ring(g.MOUNT, 1.15)]
