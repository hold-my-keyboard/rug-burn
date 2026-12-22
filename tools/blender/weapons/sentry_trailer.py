# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Sentry trailer: a tin robot gun on a single-axle trailer that a big rig tows and leaves behind.

Mounted at the tail: the hitch pin is at (0, -HITCH, 0), the floor is one unit below it. `Base` is the hitch plate that
stays on the truck, `Tow` the pin the trailer swings around, `Ammo_0` the whole trailer. In use (`_Open`) four legs fold down, the
drawbar stands on its jack and the mast lifts the gun. `Ground` is the point on the floor right under the gun: the
simulation's position of a dropped sentry.
"""

import itemkit as kit
import toymodel as rm
import toyparts as rp
from mathutils import Vector

BLUE = "#2b78ad"
CREAM = "#f3ecd9"
RED = "#d3221b"
BLACK = "#17181b"
FLOOR = -1.0
HITCH = 0.14
GUN_Y = -1.95
DECK = -0.38
# Height of the gun above the hitch, travelling and set up. Set up it must be core_sim's SENTRY_GUN_HEIGHT.
GUN_DOWN, GUN_UP = 0.74, 1.32
WHEEL = Vector((1.075, -2.06, FLOOR + 0.42))


def dot(radius, sides, at, z):
    """A dark hole: only its face, a hair above the surface it is in."""
    return rp.lathe([(radius, 0.006), (0, 0.006)], "InteriorDark", None, sides, at=at, z=z)


def hitch_plate():
    parts = [rp.slab(rp.rect(0.62, 0.40, 0.06), 0.05, "EnamelMetal", kit.STEEL, edge=0.012, steps=2, at=(0, -0.025, 0), z=(0, -1, 0), x=(1, 0, 0))]
    for x in (-0.23, 0.23):
        for z in (-0.12, 0.12):
            parts.append(rp.bolt((x, -0.05, z), (0, -1, 0), 0.042, 0.038))
    jaw = rp.fillet([(-0.10, -0.04), (0.10, -0.04), (0.075, -HITCH - 0.055), (-0.075, -HITCH - 0.055)][::-1], [0.05, 0.05, 0, 0], 4)
    for z in (-0.07, 0.07):
        parts.append(rp.slab(jaw, 0.032, "ZincAlloy", None, edge=0.008, at=(0, 0, z)))
    parts.append(rp.rod((0, -HITCH, -0.12), (0, -HITCH, 0.12), 0.026, "Chrome", None, 14, 0.008))
    parts.append(rp.ring(0.035, 0.009, "Chrome", None, 12, 5, at=(0, -HITCH, 0.15), z=(1, 0, 0)))
    return parts


def chassis():
    parts = [rp.lathe([(0.032, -0.032), (0.07, -0.032), (0.07, 0.032), (0.032, 0.032)], "ZincAlloy", None, 20, 0.008, 1, True, at=(0, -HITCH, 0))]
    parts.append(rp.box((0.09, 0.22, 0.055), "ZincAlloy", None, (0, -HITCH - 0.15, 0), 0.015))
    # A drawbar of two bent tubes with a gusset.
    for side in (-1, 1):
        path = [(side * 0.02, -0.33, 0.0), (side * 0.06, -0.48, -0.05), (side * 0.22, -0.74, -0.33), (side * 0.46, -1.02, DECK - 0.07), (side * 0.52, -1.45, DECK - 0.07)]
        parts.append(rp.hose(path, 0.045, "EnamelMetal", kit.STEEL, 9, 3))
    parts.append(rp.slab(rp.fillet([(-0.17, -0.70), (-0.04, -0.46), (0.04, -0.46), (0.17, -0.70)][::-1], 0.02, 2), 0.035, "EnamelMetal", kit.STEEL, [rp.circle(0.035, 12, (0, -0.63))], 0.008, at=(0, 0, 0), z=(0, 0.36, 0.93), x=(1, 0, 0)))
    parts[-1] = rp.move(parts[-1], (0, -0.09, -0.32))
    # Deck with a rim, two rails below, a cross beam and the axle.
    deck = rp.rect(1.58, 1.98, 0.14, (0, -2.02))
    parts.append(rp.slab(deck, 0.05, "Gunmetal", None, edge=0.01, at=(0, 0, DECK - 0.012)))
    parts.append(rp.slab(rp.rect(1.64, 2.04, 0.17, (0, -2.02)), 0.17, "EnamelMetal", BLUE, [rp.rect(1.54, 1.94, 0.12, (0, -2.02))], 0.016, 2, at=(0, 0, DECK + 0.045)))
    for x in (-0.80, 0.80):
        side = 1 if x > 0 else -1
        parts.append(rp.slab(rp.rect(1.24, 0.04, 0.008), 0.012, "EnamelMetal", CREAM, at=(side * 0.822, -2.21, DECK + 0.045), z=(side, 0, 0), x=(0, side, 0)))
    parts.append(rp.slab(rp.rect(1.20, 0.04, 0.008), 0.012, "EnamelMetal", CREAM, at=(0, -0.998, DECK + 0.045), z=(0, 1, 0), x=(-1, 0, 0)))
    for x in (-0.52, 0.52):
        parts.append(rp.box((0.09, 1.86, 0.10), "EnamelMetal", kit.STEEL, (x, -2.05, DECK - 0.075), 0.014))
        # Leaf springs: three bent strips and a clamp.
        for k in range(3):
            span = 0.40 - 0.10 * k
            bow = [(-span, 0.05), (-span * 0.5, -0.02), (0, -0.045), (span * 0.5, -0.02), (span, 0.05)]
            leaf = rp.strip(rp.fillet(bow, 0.3, 1, False), 0.022)
            parts.append(rp.slab(leaf, 0.07, "BrushedSteel", None, edge=0.004, at=(x + (0.12 if x > 0 else -0.12), WHEEL.y, DECK - 0.095 - 0.024 * k), z=(1, 0, 0), x=(0, 1, 0)))
    parts.append(rp.rod((-WHEEL.x + 0.10, WHEEL.y, WHEEL.z), (WHEEL.x - 0.10, WHEEL.y, WHEEL.z), 0.045, "Gunmetal", None, 14))
    # Mudguards.
    for side in (-1, 1):
        arch = rp.strip([(0.51 * rp.math.cos(rp.math.radians(d)), 0.51 * rp.math.sin(rp.math.radians(d))) for d in range(14, 171, 13)], 0.03)
        parts.append(rp.slab(arch, 0.36, "EnamelMetal", BLUE, edge=0.008, at=(side * 1.03, WHEEL.y, WHEEL.z), z=(1, 0, 0), x=(0, 1, 0)))
        rim = rp.strip([(0.518 * rp.math.cos(rp.math.radians(d)), 0.518 * rp.math.sin(rp.math.radians(d))) for d in range(14, 171, 13)], 0.034)
        parts.append(rp.slab(rim, 0.03, "EnamelMetal", CREAM, edge=0.006, at=(side * 1.215, WHEEL.y, WHEEL.z), z=(1, 0, 0), x=(0, 1, 0)))
    # Tail: lamps, hazard strip and a rubber bumper pair.
    y = -3.04
    parts += rp.hazard(0.78, 0.085, (0, y, DECK + 0.045), (0, -1, 0), stripes=8, thick=0.02)
    for x in (-0.55, 0.55):
        parts.append(rp.lathe([(0, 0), (0.062, 0), (0.062, 0.02), (0, 0.02)], "Chrome", None, 18, [0, 0, 0.007, 0], 1, at=(x, y + 0.004, DECK + 0.045), z=(0, -1, 0)))
        parts.append(rp.lathe([(0, 0.01), (0.047, 0.01), (0.044, 0.035), (0.02, 0.047), (0, 0.048)], "TaillightLens", None, 18, at=(x, y + 0.004, DECK + 0.045), z=(0, -1, 0)))
        parts.append(rp.box((0.11, 0.09, 0.12), "TireRubber", None, (x * 0.62, y - 0.02, DECK - 0.09), 0.02))
    # The name on both sides.
    for side in (-1, 1):
        parts.append(rp.text("SENTRY", 0.072, 0.016, "EnamelMetal", CREAM, (side * 0.818, -1.365, DECK + 0.045), (side, 0, 0), font="BlackItalic", curve=1))
    return parts


def deck_load():
    """The column of the mast, ammunition crates and what a gun crew leaves lying about."""
    parts = []
    parts.append(rp.lathe([(0, DECK), (0.36, DECK), (0.36, DECK + 0.05), (0.26, DECK + 0.08), (0.215, DECK + 0.16), (0.215, 0.20), (0.24, 0.215), (0.24, 0.26), (0.165, 0.275), (0, 0.275)], "EnamelMetal", kit.STEEL, 26, [0, 0, 0.012, 0.03, 0.04, 0, 0.01, 0.01, 0, 0], 1, at=(0, GUN_Y, 0)))
    for k in range(6):
        a = rp.TAU * k / 6
        c, s = rp.math.cos(a), rp.math.sin(a)
        parts.append(rp.bolt((0.31 * c, GUN_Y + 0.31 * s, DECK + 0.045), (0, 0, 1), 0.032, 0.03, washer=False))
        web = [(0.20, DECK + 0.05), (0.30, DECK + 0.05), (0.205, DECK + 0.33)]
        a2 = a + rp.TAU / 12
        parts.append(rp.move(rp.slab(web, 0.025, "EnamelMetal", kit.STEEL, edge=0, z=(0, -1, 0), x=(1, 0, 0)), rp.Matrix.Translation((0, GUN_Y, 0)) @ rp.turn(rp.math.degrees(a2))))
    parts.append(rp.lathe([(0.21, 0.02), (0.222, 0.02), (0.222, 0.07), (0.21, 0.07)], "EnamelMetal", "#eeb41c", 26, closed=True, at=(0, GUN_Y, 0)))
    # Two crates with lids, straps and latches in front, one at the back.
    for at, size, spin, color in (((-0.40, -1.34, 0), (0.46, 0.32, 0.25), 4, "#5d6b3a"), ((0.38, -1.36, 0), (0.36, 0.30, 0.19), -7, "#a5482a"), ((-0.36, -2.68, 0), (0.50, 0.32, 0.22), -3, "#5d6b3a")):
        w, d, h = size
        crate = [rp.box((w, d, h * 0.74), "EnamelMetal", color, (0, 0, h * 0.37), 0.014, 1),
                 rp.box((w + 0.016, d + 0.016, h * 0.28), "EnamelMetal", color, (0, 0, h * 0.87), 0.016, 1)]
        for x in (-w * 0.28, w * 0.28):
            crate.append(rp.box((0.05, d + 0.034, h * 1.02 + 0.012), "Gunmetal", None, (x, 0, h * 0.505), 0.008, 1))
            for side in (-1, 1):
                crate.append(rp.box((0.036, 0.02, 0.075), "Chrome", None, (x, side * (d / 2 + 0.02), h * 0.74), 0))
        for side in (-1, 1):
            crate.append(rp.hose([(side * (w / 2 + 0.004), -0.05, h * 0.5), (side * (w / 2 + 0.035), -0.045, h * 0.5), (side * (w / 2 + 0.035), 0.045, h * 0.5), (side * (w / 2 + 0.004), 0.05, h * 0.5)], 0.009, "Chrome", None, 5, 1))
        parts += [rp.move(p, rp.Matrix.Translation((at[0], at[1], DECK + 0.008)) @ rp.turn(spin)) for p in crate]
    # Loose cartridges and a wheel chock.
    for x, y, a in ((0.30, -2.72, 20), (0.40, -2.60, 75), (0.47, -2.78, 140)):
        parts += [rp.move(p, rp.Matrix.Translation((x, y, DECK + 0.035)) @ rp.turn(a)) for p in cartridge()]
    chock = [(-0.10, 0.0), (0.10, 0.0), (0.085, 0.03), (-0.06, 0.12), (-0.10, 0.12)]
    parts.append(rp.slab(chock, 0.13, "ColorPlastic", "#eeb41c", edge=0.01, at=(0.62, -2.50, DECK + 0.012), z=(1, 0, 0), x=(0, 1, 0)))
    return parts


def cartridge():
    """A fat little round lying along +Y."""
    y = (0, 1, 0)
    return [rp.lathe([(0, -0.09), (0.03, -0.09), (0.03, -0.078), (0.025, -0.072), (0.029, -0.064), (0.029, 0.03), (0.02, 0.048), (0, 0.048)], "Brass", None, 7, z=y),
            rp.lathe([(0, 0.04), (0.02, 0.04), (0.018, 0.08), (0.006, 0.106), (0, 0.106)], "Copper", None, 6, z=y)]


def wheel(side):
    """A fat ribbed tyre on a tin rim with a red hub cap."""
    x = (side, 0, 0)
    c = (side * WHEEL.x, WHEEL.y, WHEEL.z)
    tyre = [(0.24, -0.13), (0.35, -0.145), (0.40, -0.12), (0.405, 0.12), (0.35, 0.145), (0.24, 0.13)]
    parts = [rp.lathe(tyre, "TireRubber", None, 26, [0, 0.04, 0.03, 0.03, 0.04, 0], 1, True, at=c, z=x)]
    for k in range(20):
        for row, z in ((0, -0.072), (0.5, 0.072)):
            lug = rp.box((0.032, 0.072, 0.115), "TireRubber", None, (0.408, 0, z), 0)
            parts.append(rp.move(lug, rp.frame(c, x) @ rp.turn(18 * (k + row))))
    rim = [(0, 0.02), (0.14, 0.02), (0.18, 0.06), (0.205, 0.115), (0.262, 0.132), (0.262, 0.108), (0.25, 0.04), (0.25, -0.12), (0, -0.12)]
    parts.append(rp.lathe(rim, "EnamelMetal", CREAM, 24, [0, 0.02, 0.02, 0.02, 0.006, 0, 0, 0, 0], 1, at=c, z=x))
    parts.append(rp.lathe([(0, 0.01), (0.088, 0.01), (0.08, 0.07), (0.05, 0.09), (0, 0.095)], "EnamelMetal", RED, 20, [0, 0, 0.012, 0.012, 0], 1, at=c, z=x))
    for k in range(5):
        a = rp.TAU * k / 5
        spot = rp.frame(c, x) @ Vector((0.122 * rp.math.cos(a), 0.122 * rp.math.sin(a), 0.02))
        parts.append(rp.bolt(spot, x, 0.018, 0.022, washer=False))
    for k in range(8):
        hole = dot(0.021, 7, (0.206, 0, 0.112), (-0.55, 0, 1))
        parts.append(rp.move(hole, rp.frame(c, x) @ rp.turn(45 * k)))
    return parts


LEGS = {"FL": (-1, -1.10), "FR": (1, -1.10), "RL": (-1, -2.94), "RR": (1, -2.94)}
LEG_TURN = 143


def leg(side, y):
    """An outrigger, built standing on the floor and then folded up."""
    top = Vector((side * 0.86, y, DECK - 0.03))
    foot = Vector((side * (0.86 + 0.40), y, FLOOR + 0.05))
    along = (foot - top).normalized()
    parts = [rp.disc(0.06, 0.13, "ZincAlloy", None, 16, 0.01, at=top, z=(0, 1, 0), steps=1),
             rp.rod(top + along * 0.03, top + along * 0.46, 0.05, "EnamelMetal", BLUE, 4, 0.008, 0.044),
             rp.rod(top + along * 0.40, foot - along * 0.02, 0.026, "Chrome", None, 12),
             rp.disc(0.05, 0.035, "ZincAlloy", None, 6, 0.006, at=top + along * 0.47, z=along),
             rp.ball(0.042, "ZincAlloy", None, foot + Vector((0, 0, 0.005)), 10, 5),
             rp.lathe([(0, 0), (0.135, 0), (0.135, 0.018), (0.05, 0.045), (0, 0.045)], "EnamelMetal", "#eeb41c", 13, [0, 0.006, 0.006, 0.01, 0], 1, at=(foot.x, y, FLOOR + 0.004))]
    back = rp.turn(-side * LEG_TURN, "Y", top)
    return [rp.move(p, back) for p in parts], top


def jack():
    """The screw jack that holds up the drawbar."""
    y = -0.66
    parts = [rp.rod((0, y, -0.60), (0, y, 0.10), 0.03, "Chrome", None, 14),
             rp.lathe([(0, 0), (0.11, 0), (0.11, 0.016), (0.04, 0.045), (0, 0.045)], "EnamelMetal", "#eeb41c", 13, [0, 0.005, 0.005, 0.01, 0], 1, at=(0, y, -0.62)),
             rp.rod((0, y, 0.10), (0.13, y, 0.10), 0.013, "Chrome", None, 8, 0.004),
             rp.rod((0.12, y, 0.08), (0.12, y, 0.19), 0.02, "ColorPlastic", RED, 10, 0.006)]
    return parts


def mast(z):
    """What the mast carries: the lift tube and the ring the gun turns on."""
    parts = [rp.rod((0, GUN_Y, -0.36), (0, GUN_Y, z - 0.29), 0.145, "Chrome", None, 28)]
    for k in range(3):
        parts.append(rp.lathe([(0.144, 0), (0.1475, 0), (0.1475, 0.03), (0.144, 0.03)], "EnamelMetal", RED, 22, at=(0, GUN_Y, -0.28 + 0.16 * k)))
    parts.append(rp.lathe([(0, z - 0.32), (0.17, z - 0.32), (0.33, z - 0.265), (0.33, z - 0.225), (0, z - 0.225)], "EnamelMetal", kit.STEEL, 28, [0, 0.01, 0.01, 0.008, 0], 1, at=(0, GUN_Y, 0)))
    teeth = [(r * rp.math.cos(rp.TAU * (k + d) / 24), r * rp.math.sin(rp.TAU * (k + d) / 24)) for k in range(24) for d, r in ((-0.32, 0.325), (-0.2, 0.352), (0.2, 0.352), (0.32, 0.325))]
    parts.append(rp.slab(teeth, 0.03, "BrushedSteel", None, edge=0, at=(0, GUN_Y, z - 0.243)))
    return parts


def carriage(z):
    """The turning platform: cheeks that hold the gun, the ammunition box with its belt and a small radar mast."""
    p = Vector((0, GUN_Y, z))
    parts = [rp.disc(0.31, 0.05, "Gunmetal", None, 30, 0.012, at=p + Vector((0, 0, -0.20)), steps=1)]
    cheek = rp.fillet([(-0.20, -0.18), (0.20, -0.18), (0.12, 0.10), (-0.12, 0.10)], [0.02, 0.02, 0.11, 0.11], 3)
    for side in (-1, 1):
        x = side * 0.20
        parts.append(rp.slab(cheek, 0.05, "EnamelMetal", BLUE, [rp.circle(0.034, 9, (0.10, -0.115)), rp.circle(0.034, 9, (-0.10, -0.115))], 0.012, 1, at=p + Vector((x, 0, 0)), z=(1, 0, 0), x=(0, 1, 0)))
        parts.append(rp.lathe([(0, 0), (0.075, 0), (0.075, 0.018), (0.045, 0.034), (0, 0.034)], "Brass", None, 18, [0, 0, 0.006, 0.006, 0], 1, at=p + Vector((side * 0.224, 0, 0)), z=(side, 0, 0)))
        parts.append(rp.bolt(p + Vector((side * 0.257, 0, 0)), (side, 0, 0), 0.028, 0.026, washer=False))
    # Ammunition box on an outrigger to the right.
    q = p + Vector((0.42, -0.06, -0.05))
    parts.append(rp.box((0.22, 0.38, 0.29), "EnamelMetal", "#5d6b3a", q, 0.02, 2))
    parts.append(rp.box((0.235, 0.395, 0.04), "EnamelMetal", "#5d6b3a", q + Vector((0, 0, 0.09)), 0.012))
    parts.append(rp.box((0.30, 0.12, 0.05), "EnamelMetal", kit.STEEL, p + Vector((0.30, -0.06, -0.175)), 0.012))
    parts.append(rp.text("50", 0.12, 0.014, "ColorPlastic", CREAM, q + Vector((0.111, 0, -0.03)), (1, 0, 0)))
    # The belt: rounds side by side on an arch from the box over the cheek into the gun.
    arch = rp.smooth_path([q + Vector((0.0, 0.02, 0.13)), q + Vector((-0.01, 0.02, 0.24)), p + Vector((0.30, -0.04, 0.265)), p + Vector((0.19, -0.04, 0.19)), p + Vector((0.12, -0.04, 0.085))], 14)
    walked, spots = 0.0, []
    for a, b in zip(arch, arch[1:]):
        step = (b - a).length
        while walked <= step:
            spots.append((a.lerp(b, walked / step), (b - a).normalized()))
            walked += 0.0605
        walked -= step
    for spot, along in spots:
        m = rp.Matrix((along, (0, 1, 0), along.cross(Vector((0, 1, 0))))).transposed().to_4x4()
        m.translation = spot
        parts += [rp.move(c, m) for c in cartridge()]
        parts.append(rp.move(rp.box((0.066, 0.03, 0.05), "Gunmetal", None, (0.03, -0.02, 0), 0), m))
    # Radar mast at the back left.
    r = p + Vector((-0.34, -0.16, -0.18))
    parts.append(rp.rod(p + Vector((-0.18, -0.16, -0.18)), r, 0.022, "ZincAlloy", None, 8))
    parts.append(rp.rod(r + Vector((0, 0, -0.03)), r + Vector((0, 0, 0.60)), 0.016, "Chrome", None, 10, 0.004))
    parts.append(rp.lathe([(0, 0), (0.035, 0), (0.035, 0.05), (0, 0.05)], "Gunmetal", None, 14, [0, 0, 0.01, 0], at=r + Vector((0, 0, 0.56))))
    return parts, r + Vector((0, 0, 0.62))


def radar(at):
    """A little dish with a feed horn; it keeps turning."""
    m = rp.frame(at + Vector((0, 0.01, 0.07)), (0, 1, 0.12))
    bowl = [(0, -0.012), (0.05, -0.006), (0.10, 0.022), (0.125, 0.052), (0.115, 0.058), (0.092, 0.034), (0.046, 0.008), (0, 0.002)]
    parts = [rp.move(rp.lathe(bowl, "EnamelMetal", CREAM, 24), m), rp.move(rp.rod((0, 0, 0), (0, 0, 0.09), 0.007, "Chrome", None, 8), m), rp.move(rp.ball(0.018, "ColorPlastic", RED, (0, 0, 0.095), 8, 5), m)]
    parts.append(rp.rod(at + Vector((0, 0, -0.012)), at + Vector((0, 0, 0.07)), 0.013, "ZincAlloy", None, 8))
    return parts


def gun(z):
    """The receiver with the robot's eye on top."""
    p = Vector((0, GUN_Y, z))
    parts = [rp.box((0.25, 0.56, 0.20), "EnamelMetal", BLUE, p + Vector((0, 0.02, 0)), 0.035, 2)]
    parts.append(rp.box((0.17, 0.12, 0.13), "Gunmetal", None, p + Vector((0, -0.29, 0)), 0.02))
    parts.append(rp.box((0.262, 0.05, 0.212), "EnamelMetal", CREAM, p + Vector((0, 0.19, 0)), 0.02))
    # Perforated cooling jacket.
    y = (0, 1, 0)
    parts.append(rp.lathe([(0, 0.27), (0.088, 0.27), (0.088, 0.33), (0.072, 0.345), (0.072, 0.72), (0.085, 0.735), (0.085, 0.775), (0.05, 0.79), (0, 0.79)], "Gunmetal", None, 20, [0, 0, 0.008, 0, 0, 0.006, 0.01, 0, 0], 1, at=p, z=y))
    for ring in range(4):
        for k in range(6):
            hole = dot(0.023, 7, (0.0685, 0, 0.40 + 0.09 * ring), (1, 0, 0))
            parts.append(rp.move(hole, rp.frame(p, y) @ rp.turn(60 * k + 30 * (ring % 2))))
    # The eye: a barrel-shaped tin head with a chrome bezel and an angry lid.
    e = p + Vector((0, 0.03, 0.255))
    parts.append(rp.lathe([(0, -0.20), (0.10, -0.20), (0.165, -0.14), (0.182, 0.0), (0.172, 0.12), (0.15, 0.135), (0, 0.135)], "EnamelMetal", BLUE, 26, [0, 0.03, 0.04, 0.08, 0.01, 0, 0], 2, at=e, z=y))
    parts.append(rp.ring(0.148, 0.026, "Chrome", None, 26, 7, at=e + Vector((0, 0.14, 0)), z=y))
    parts.append(rp.lathe([(0, 0.10), (0.13, 0.10), (0.13, 0.142), (0, 0.142)], "InteriorDark", None, 28, at=e, z=y))
    for k in range(3):
        parts.append(rp.ring(0.120 - 0.024 * k, 0.006, "Gunmetal", None, 18, 3, at=e + Vector((0, 0.145, 0)), z=y))
    lid = [(0.21 * rp.math.cos(rp.math.radians(d)), 0.21 * rp.math.sin(rp.math.radians(d))) for d in range(18, 163, 12)]
    lid = rp.slab(rp.strip(lid, 0.024), 0.20, "EnamelMetal", CREAM, edge=0.008, at=(0, 0, 0), z=y, x=(-1, 0, 0))
    parts.append(rp.move(lid, rp.Matrix.Translation(e + Vector((0, 0.13, -0.01))) @ rp.turn(-12, "X")))
    # Ears with status lamps, and the neck.
    for side in (-1, 1):
        parts.append(rp.lathe([(0, 0), (0.07, 0), (0.07, 0.03), (0.035, 0.05), (0, 0.05)], "Brass", None, 16, [0, 0, 0.008, 0.008, 0], 1, at=e + Vector((side * 0.17, -0.02, 0)), z=(side, 0, 0)))
        parts.append(rp.rod(e + Vector((side * 0.205, -0.02, 0)), e + Vector((side * 0.25, -0.05, 0.22)), 0.008, "Chrome", None, 8))
        parts.append(rp.ball(0.024, "ColorPlastic", RED, e + Vector((side * 0.25, -0.05, 0.23)), 10, 6))
    parts.append(rp.box((0.16, 0.22, 0.10), "Gunmetal", None, p + Vector((0, 0.0, 0.11)), 0.02))
    # Grip and trigger lines at the back: hydraulic lines down to the platform.
    for x in (-0.07, 0.07):
        parts.append(rp.hose([p + Vector((x, -0.30, -0.04)), p + Vector((x, -0.40, -0.06)), p + Vector((x * 1.2, -0.38, -0.17)), p + Vector((x * 1.2, -0.22, -0.18))], 0.014, "BlackPlastic", None, 6, 3))
    return parts


def barrel(z):
    p = Vector((0, GUN_Y, z))
    y = (0, 1, 0)
    parts = [rp.lathe([(0, 0.70), (0.038, 0.70), (0.036, 0.97), (0.055, 0.98), (0.055, 1.10), (0.028, 1.112), (0.024, 1.10), (0.024, 1.02), (0, 1.02)], "BrushedSteel", None, 18, [0, 0, 0, 0.006, 0.008, 0.004, 0, 0, 0], 1, at=p, z=y)]
    for side in (-1, 1):
        for dy in (1.015, 1.06):
            parts.append(rp.box((0.012, 0.022, 0.05), "InteriorDark", None, p + Vector((side * 0.0505, dy, 0)), 0.002, 1))
    return parts


rm.tk.start()
fixed = rm.part("Base", hitch_plate())
tow = rm.empty("Tow", (0, -HITCH, 0), fixed)
trailer = rm.part("Ammo_0", chassis() + deck_load(), tow, (0, -HITCH, 0))
for name, side in (("Roll_L", -1), ("Roll_R", 1)):
    rm.part(name, wheel(side), trailer, (side * WHEEL.x, WHEEL.y, WHEEL.z))
for corner, (side, y) in LEGS.items():
    pieces, pivot = leg(side, y)
    stand = rm.part(f"Leg_{corner}", pieces, trailer, pivot)
    rm.pose(stand, "Open", turn=(0, 1, 0, side * LEG_TURN))
screw = rm.part("Jack", jack(), trailer, (0, -0.66, 0))
rm.pose(screw, "Open", move=(0, 0, FLOOR + 0.62))
lift = rm.part("Mast", mast(GUN_DOWN), trailer, (0, GUN_Y, 0))
rm.pose(lift, "Open", move=(0, 0, GUN_UP - GUN_DOWN))
pieces, dish = carriage(GUN_DOWN)
ring = rm.part("Yaw", pieces, lift, (0, GUN_Y, GUN_DOWN - 0.22))
rm.part("Spin_Y_Radar", radar(dish), ring, dish)
cradle = rm.part("Pitch", gun(GUN_DOWN), ring, (0, GUN_Y, GUN_DOWN))
eye = Vector((0, GUN_Y + 0.03, GUN_DOWN + 0.255))
rm.part("Glow_0", [rp.lathe([(0, 0.13), (0.056, 0.13), (0.05, 0.158), (0.028, 0.172), (0, 0.176)], "ColorGlow", "#ff2a1a", 22, at=eye, z=(0, 1, 0))], cradle, eye)
slide = rm.part("Recoil", barrel(GUN_DOWN), cradle, (0, GUN_Y, GUN_DOWN))
rm.socket("Muzzle_0", (0, GUN_Y + 1.12, GUN_DOWN), slide)
rm.socket("Ground", (0, GUN_Y, FLOOR), trailer)
rm.finish("weapons/sentry_trailer", {"front": (-35, 18, 1.0), "chase": (180, 30, 1.0), "side": (90, 6, 1.0), "gun": (-35, 14, 2.2, (0, GUN_Y, GUN_DOWN))}, act_views={"open": (-40, 14, 0.95), "open rear": (145, 16, 0.95)})
