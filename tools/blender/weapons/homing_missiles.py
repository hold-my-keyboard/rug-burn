# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Homing micro-missiles: four in a flat rack on the rear deck, under two lids that open like wings.

`Rack` tilts up at the front and `Lid_L`, `Lid_R` swing out while the item is in use (their `_Open` poses).
`Ammo_0`..`Ammo_3` disappear one after the other; each carries its own green ready lamp at the back, so somebody
behind the car can count them. Low on purpose: a tank's gun has to pass over it.
"""

import ordnance
import toymodel as rm
import toyparts as rp

FRAME = "#3b474f"
LID = "#eeb41c"
HINGE = (0, -0.52, 0.13)
TILT = 25
LANES = (-0.19, 0.19, -0.57, 0.57)
AXIS_Z = 0.345


def base():
    parts = []
    holes = [rp.rect(0.42, 0.5, 0.08, (x, 0.12)) for x in (-0.36, 0.36)] + [rp.slot_hole(0.8, 0.14, (0, -0.32))]
    parts.append(rp.slab(rp.rect(1.46, 1.24, 0.1), 0.06, "EnamelMetal", FRAME, holes, 0.014, 2, at=(0, 0, 0.055)))
    for x in (-0.63, 0.63):
        for y in (-0.5, 0.5):
            parts.append(rp.lathe([(0, -0.015), (0.095, -0.015), (0.08, 0.035), (0, 0.035)], "TireRubber", None, 16, at=(x, y, 0)))
            parts.append(rp.bolt((x, y, 0.084), (0, 0, 1), 0.052, 0.045))
        # Rubber stops the rack rests on.
        parts.append(rp.lathe([(0, 0), (0.05, 0), (0.042, 0.06), (0, 0.06)], "TireRubber", None, 14, [0, 0, 0.014, 0], at=(x * 0.86, 0.43, 0.083)))
    # Hinge brackets and the pin.
    for x in (-0.48, 0.48):
        ear = rp.fillet([(-0.16, 0.0), (0.16, 0.0), (0.05, 0.11), (-0.05, 0.11)], [0.0, 0.0, 0.05, 0.05], 4)
        parts.append(rp.slab(ear, 0.06, "EnamelMetal", FRAME, edge=0.01, at=(x, HINGE[1], 0.07), z=(1, 0, 0), x=(0, 1, 0)))
    parts.append(rp.rod((-0.6, HINGE[1], HINGE[2]), (0.6, HINGE[1], HINGE[2]), 0.032, "Chrome", None, 14, 0.006))
    for x in (-0.6, 0.6):
        parts.append(rp.disc(0.05, 0.03, "ZincAlloy", None, 14, 0.008, at=(x, HINGE[1], HINGE[2]), z=(1, 0, 0)))
    # Socket for the cable to the car.
    parts.append(rp.box((0.2, 0.1, 0.09), "BlackPlastic", None, (0.3, -0.62, 0.075), 0.02))
    parts.append(rp.hose([(0.3, -0.66, 0.08), (0.3, -0.72, 0.075), (0.42, -0.735, 0.05), (0.56, -0.66, 0.02)], 0.026, "BlackPlastic", None, 8, 7))
    return parts


def strut():
    """A lifting ram, lying down at rest. Built from its lower eye at the origin along +Y."""
    parts = [
        rp.disc(0.042, 0.06, "ZincAlloy", None, 14, 0.008, z=(1, 0, 0)),
        rp.rod((0, 0.02, 0), (0, 0.3, 0), 0.038, "EnamelMetal", LID, 14, 0.008),
        rp.disc(0.044, 0.03, "ZincAlloy", None, 14, 0.006, at=(0, 0.3, 0), z=(0, 1, 0)),
        rp.rod((0, 0.3, 0), (0, 0.49, 0), 0.021, "Chrome", None, 12),
        rp.disc(0.034, 0.05, "ZincAlloy", None, 14, 0.008, at=(0, 0.505, 0), z=(1, 0, 0)),
    ]
    # At rest it leans forward by 8 degrees.
    return [rp.move(p, rp.turn(8, "X")) for p in parts]


def rack():
    parts = []
    # Pressed floor with a rib under every missile gap.
    parts.append(rp.slab(rp.rect(1.60, 1.18, 0.05), 0.036, "EnamelMetal", FRAME, [rp.slot_hole(0.5, 0.1, (x, -0.02), 90) for x in (-0.57, -0.19, 0.19, 0.57)], 0.01, at=(0, 0.0, 0.175)))
    wall = rp.fillet([(-0.6, 0.15), (0.585, 0.15), (0.585, 0.40), (0.47, 0.515), (-0.6, 0.515)], [0.03, 0.03, 0.05, 0.06, 0.03], 4)
    holes = [rp.slot_hole(0.26, 0.12, (y, 0.33), 0) for y in (-0.34, 0.0, 0.32)]
    for x in (-0.80, 0.80):
        parts.append(rp.slab(wall, 0.045, "EnamelMetal", FRAME, holes, 0.012, 2, at=(x, 0, 0), z=(1, 0, 0), x=(0, 1, 0)))
        side = 1 if x > 0 else -1
        for y in (-0.5, -0.17, 0.16, 0.5):
            parts.append(rp.rivet((x + side * 0.022, y, 0.205), (side, 0, 0), 0.024))
    # Blast plate with a round window for every nozzle, and the front gate with open notches.
    windows = [rp.circle(0.128, 20, (x, AXIS_Z)) for x in LANES]
    plate = rp.rect(1.60, 0.375, 0.04, (0, 0.335))
    parts.append(rp.slab(plate, 0.04, "BrushedSteel", None, windows, 0.01, at=(0, -0.575, 0), z=(0, -1, 0), x=(1, 0, 0)))
    for x in LANES:
        parts.append(rp.ring(0.132, 0.014, "Gunmetal", None, 20, 5, at=(x, -0.597, AXIS_Z), z=(0, 1, 0)))
    gate = [(-0.80, 0.15), (0.80, 0.15), (0.80, 0.42)]
    for x in (0.57, 0.19, -0.19, -0.57):
        gate += [(x + 0.15, 0.42), (x + 0.15, 0.36)]
        gate += [(x + 0.15 * px, 0.345 + 0.15 * py) for px, py in ((0.92, -0.39), (0.62, -0.78), (0.2, -0.98), (-0.2, -0.98), (-0.62, -0.78), (-0.92, -0.39))]
        gate += [(x - 0.15, 0.36), (x - 0.15, 0.42)]
    gate += [(-0.80, 0.42)]
    parts.append(rp.slab(gate, 0.045, "EnamelMetal", LID, edge=0.01, at=(0, 0.555, 0), z=(0, -1, 0), x=(1, 0, 0)))
    # Dividers and rubber cradles.
    for x in (-0.38, 0.0, 0.38):
        sheet = rp.fillet([(-0.56, 0.18), (0.54, 0.18), (0.54, 0.30), (0.42, 0.44), (-0.56, 0.44)], [0, 0, 0.03, 0.05, 0.03], 3)
        parts.append(rp.slab(sheet, 0.022, "EnamelMetal", FRAME, [rp.slot_hole(0.6, 0.1, (-0.1, 0.32))], 0.007, at=(x, 0, 0), z=(1, 0, 0), x=(0, 1, 0)))
    for x in LANES:
        for y in (-0.33, 0.3):
            saddle = [(-0.15, 0.0), (0.15, 0.0), (0.15, 0.13)] + [(0.13 * -c, 0.152 - 0.13 * s) for c, s in ((-0.94, 0.34), (-0.6, 0.8), (0, 1.0), (0.6, 0.8), (0.94, 0.34))] + [(-0.15, 0.13)]
            parts.append(rp.slab(saddle, 0.07, "TireRubber", None, edge=0.01, at=(x, y, 0.185), z=(0, -1, 0), x=(1, 0, 0)))
    # Eyes the rams push on, hinge eyes, and a small seeker box on the front corner.
    for x in (-0.36, 0.36):
        parts.append(rp.box((0.07, 0.12, 0.07), "ZincAlloy", None, (x, 0.32, 0.155), 0.015))
    for x in (-0.40, 0.40):
        parts.append(rp.box((0.09, 0.12, 0.08), "ZincAlloy", None, (x, HINGE[1], 0.14), 0.02))
    for x in (-0.80, 0.80):
        parts += rp.hinge((x, -0.3, 0.522), 0.2, 0.022, (0, 1, 0), "Chrome")
        parts += rp.hinge((x, 0.26, 0.522), 0.2, 0.022, (0, 1, 0), "Chrome")
    parts += rp.hazard(1.5, 0.075, (0, -0.594, 0.20), (0, -1, 0), stripes=12, thick=0.02)
    return parts


def lid(side):
    """The leaf over the two missiles on one side (-1 left, 1 right), closed."""
    x0, x1 = 0.012, 0.815
    mid = (x0 + x1) / 2
    windows = [rp.slot_hole(0.80, 0.19, (c, -0.06), 90, 8) for c in (0.19, 0.57)]
    parts = [rp.slab(rp.rect(x1 - x0, 1.10, 0.06, (mid, 0)), 0.036, "EnamelMetal", LID, windows, 0.012, 2)]
    for c in (0.19, 0.57):
        for y in (0.405, 0.465):
            arrow = [(-0.075, -0.028), (0, 0.022), (0.075, -0.028), (0.075, 0.004), (0, 0.054), (-0.075, 0.004)]
            parts.append(rp.on_surface([(c + px, y + py) for px, py in arrow], 0.014, "EnamelMetal", ordnance.BLACK, at=(0, 0, 0.018)))
    parts.append(rp.box((0.03, 0.86, 0.022), "EnamelMetal", LID, (0.38, -0.06, 0.022), 0.009))
    # A grab handle by the seam, and a rim that closes over the side wall.
    for y in (-0.10, 0.10):
        parts.append(rp.rod((0.05, y, 0.0), (0.05, y, 0.055), 0.012, "Chrome", None, 8))
    parts.append(rp.rod((0.05, -0.115, 0.055), (0.05, 0.115, 0.055), 0.015, "Chrome", None, 10, 0.005))
    for y in (-0.49, 0.40):
        parts.append(rp.screw((0.74, y, 0.017), (0, 0, 1), 0.03))
    if side < 0:
        parts = mirror(parts)
    return [rp.move(p, (0, 0, 0.548)) for p in parts]


def mirror(parts):
    both = rp.mirrored(parts)
    for p in both[: len(parts)]:
        rp.bpy.data.objects.remove(p)
    return both[len(parts):]


rm.tk.start()
fixed = rm.part("Base", base())
tray = rm.part("Rack", rack(), fixed, HINGE)
rm.pose(tray, "Open", turn=(1, 0, 0, TILT))
for name, side in (("Lid_L", -1), ("Lid_R", 1)):
    leaf = rm.part(name, lid(side), tray, (side * 0.80, 0, 0.522))
    rm.pose(leaf, "Open", turn=(0, 1, 0, side * 112))
for name, x in (("Ram_L", -0.36), ("Ram_R", 0.36)):
    # From the eye on the base to the eye under the rack: 0.50 long at rest, 0.59 and steep when raised.
    ram = rm.part(name, strut(), fixed)
    ram.location = (x, -0.18, 0.115)
    rm.pose(ram, "Open", turn=(1, 0, 0, 42), scale=(1, 1.15, 1))
for index, x in enumerate(LANES):
    parts = ordnance.missile(index + 1, (x, 0.005, AXIS_Z))
    parts.append(rp.lathe([(0, -0.01), (0.022, -0.01), (0.022, 0.012), (0.012, 0.022), (0, 0.024)], "ColorGlow", "#3dff66", 12, at=(x + 0.13, -0.594, 0.478), z=(0, -1, 0)))
    rm.part(f"Ammo_{index}", parts, tray, (x, 0, AXIS_Z))
    rm.socket(f"Muzzle_{index}", (x, 0.66, AXIS_Z), tray)
rm.finish("weapons/homing_missiles", {"front": (-32, 26, 1.0), "chase": (180, 40, 1.05), "side": (90, 8, 1.0)}, act_views={"open front": (-35, 20, 0.95), "open rear": (150, 22, 0.95), "open side": (90, 8, 0.95)})
