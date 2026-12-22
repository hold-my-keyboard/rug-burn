# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Cap-mine dispenser: a coin-changer column of four crown-cap mines with a chute at the back.

Mounted at the tail: the mounting face is y = 0, everything hangs behind it. `Ammo_0` is the lowest mine. As the
magazine empties the sprung `Follower` sinks (`_Low`) and `Spring` grows after it. `Gate` flips up at each drop.
"""

import itemkit as kit
import ordnance
import toymodel as rm
import toyparts as rp

YELLOW = "#eeb41c"
Y = -0.63
FLOOR = -0.35
PITCH = 0.152
RIM = 0.60
# One colour per mine, the lowest first. There are as many as core_sim gives the item as ammunition.
COLORS = ("#d3221b", "#2a66c4", "#efece2", "#e8791c")
STACK = PITCH * len(COLORS)
TOP = FLOOR + STACK + 0.23


def base():
    parts = kit.rear_bracket(0.96, 0.74, -0.05, 0.36, 0.42, -0.40)
    # Cast foot: a floor with a rim that is open at the back.
    parts.append(rp.lathe([(0, FLOOR - 0.08), (RIM - 0.05, FLOOR - 0.08), (RIM + 0.012, FLOOR - 0.03), (RIM + 0.012, FLOOR), (0, FLOOR)], "EnamelMetal", YELLOW, 44, [0, 0.03, 0.015, 0.012, 0], 2, at=(0, Y, 0)))
    parts.append(rp.move(rp.arc_bar(0.535, RIM, FLOOR - 0.01, FLOOR + 0.185, -36, 216, "EnamelMetal", YELLOW, 32), (0, Y, 0)))
    parts.append(rp.move(rp.arc_bar(0.525, RIM + 0.014, FLOOR + 0.17, FLOOR + 0.2, -37, 217, "EnamelMetal", YELLOW, 32), (0, Y, 0)))
    # Four pillars with acorn nuts, and the head ring.
    for degrees in (38, 142, 214, 326):
        a = rp.math.radians(degrees)
        x, y = 0.565 * rp.math.cos(a), Y + 0.565 * rp.math.sin(a)
        parts.append(rp.rod((x, y, FLOOR + 0.1), (x, y, TOP + 0.02), 0.03, "Chrome", None, 14))
        parts.append(rp.lathe([(0, 0), (0.05, 0), (0.05, 0.035), (0.036, 0.055), (0.018, 0.078), (0, 0.082)], "ZincAlloy", None, 6, at=(x, y, TOP + 0.075)))
        parts.append(rp.lathe([(0, 0), (0.055, 0), (0.048, 0.03), (0, 0.03)], "ZincAlloy", None, 14, at=(x, y, FLOOR + 0.195)))
    parts.append(rp.lathe([(0.50, TOP), (0.635, TOP), (0.635, TOP + 0.08), (0.50, TOP + 0.08)], "EnamelMetal", YELLOW, 44, 0.018, 2, True, at=(0, Y, 0)))
    parts.append(rp.lathe([(0, TOP + 0.055), (0.52, TOP + 0.055), (0.47, TOP + 0.085), (0.30, TOP + 0.13), (0, TOP + 0.13)], "Gunmetal", None, 40, [0, 0, 0.02, 0.05, 0], 3, at=(0, Y, 0)))
    parts.append(rp.lathe([(0, TOP - 0.03), (0.40, TOP - 0.03), (0.40, TOP + 0.07), (0, TOP + 0.07)], "Gunmetal", None, 28, at=(0, Y, 0)))
    # Raised name on the head, read from behind.
    parts.append(rp.text("CAPS", 0.15, 0.02, "ColorPlastic", "#efece2", (0, Y, TOP + 0.13), (0, 0, 1), (0, 1, 0), "BlackItalic"))
    # The scale beside the stack: one mark per mine.
    a = rp.math.radians(-2)
    tall = STACK + 0.05
    scale = [rp.slab(rp.rect(0.10, tall, 0.02), 0.022, "BrushedSteel", None, [rp.slot_hole(tall - 0.08, 0.028, (0.0, 0), 90)], 0.006)]
    for i in range(len(COLORS) + 1):
        scale.append(rp.box((0.03, 0.009, 0.012), "EnamelMetal", ordnance.BLACK, (-0.033, (0.13 * i - 0.065 * len(COLORS)), 0.012), 0.002, 1))
    parts += [rp.move(p, rp.facing((0.62 * rp.math.cos(a), Y + 0.62 * rp.math.sin(a), FLOOR + 0.17 + tall / 2), (1, 0, 0))) for p in scale]
    # The chute: a bent steel channel with two rollers and a turned-up lip.
    down = rp.Vector((0, -rp.math.cos(0.36), -rp.math.sin(0.36)))
    at = rp.Vector((0, Y - 0.52, FLOOR - 0.045))
    side = rp.fillet([(-0.51, 0.115), (-0.51, 0.0), (0.51, 0.0), (0.51, 0.115)], [0, 0.05, 0.05, 0], 4, False)
    parts.append(rp.slab(rp.strip(side, 0.03), 0.46, "BrushedSteel", None, edge=0.008, at=at + down * 0.19, z=down, x=(1, 0, 0)))
    parts.append(rp.box((0.99, 0.035, 0.05), "BrushedSteel", None, at + down * 0.405 + rp.Vector((0, 0, 0.03)), 0.012))
    for step in (0.13, 0.27):
        c = at + down * step + rp.Vector((0, 0, 0.028))
        parts.append(rp.rod(c + rp.Vector((-0.44, 0, 0)), c + rp.Vector((0.44, 0, 0)), 0.026, "TireRubber", None, 12, 0.006))
        parts.append(rp.rod(c + rp.Vector((-0.535, 0, 0)), c + rp.Vector((0.535, 0, 0)), 0.012, "Chrome", None, 8))
    # Struts that carry the chute.
    for x in (-0.36, 0.36):
        parts.append(rp.rod((x, Y - 0.30, FLOOR - 0.06), at + down * 0.30 + rp.Vector((x, 0, -0.03)), 0.022, "ZincAlloy", None, 10))
    for k in range(3):
        a = rp.math.radians(20 + 70 * k)
        parts.append(rp.screw(((RIM + 0.004) * rp.math.cos(a), Y + (RIM + 0.004) * rp.math.sin(a), FLOOR + 0.085), (rp.math.cos(a), rp.math.sin(a), 0), 0.032))
    return parts


def gate():
    """The striped flap over the exit slot, hinged at its upper edge."""
    parts = [rp.move(rp.arc_bar(RIM - 0.035, RIM - 0.005, FLOOR + 0.012, FLOOR + 0.165, 219, 321, "EnamelMetal", YELLOW, 16), (0, Y, 0))]
    for k in range(6):
        a = 224 + 16.4 * k
        bar = rp.arc_bar(RIM - 0.02, RIM + 0.004, FLOOR + 0.022, FLOOR + 0.155, a, a + 8, "EnamelMetal", ordnance.BLACK, 2)
        parts.append(rp.move(bar, (0, Y, 0)))
    parts.append(rp.move(rp.arc_bar(RIM - 0.03, RIM + 0.03, FLOOR + 0.014, FLOOR + 0.034, 262, 278, "Chrome", None, 3), (0, Y, 0)))
    return parts


def follower(z):
    parts = [rp.lathe([(0.19, z), (0.43, z), (0.43, z + 0.03), (0.33, z + 0.05), (0.19, z + 0.05)], "BrushedSteel", None, 32, [0.006, 0.008, 0.008, 0.01, 0.006], 2, True, at=(0, Y, 0))]
    parts.append(rp.box((0.24, 0.02, 0.026), "ColorPlastic", ordnance.RED, (0.53, Y - 0.022, z + 0.02), 0.006, 1))
    arrow = [(-0.03, 0.026), (-0.03, -0.026), (0.02, 0.0)]
    parts.append(rp.slab(arrow[::-1], 0.024, "ColorPlastic", ordnance.RED, edge=0.005, at=(0.648, Y - 0.045, z + 0.02), z=(1, 0, 0), x=(0, 1, 0)))
    return parts


rm.tk.start()
fixed = rm.part("Base", base())
for index, color in enumerate(COLORS):
    z = FLOOR + 0.004 + PITCH * index
    face = "#efece2" if color != "#efece2" else "#2a66c4"
    rm.part(f"Ammo_{index}", [rp.move(p, rp.Matrix.Translation((0, Y, z)) @ rp.turn(17 * index)) for p in ordnance.mine(color, face, stacked=True)], fixed, (0, Y, z), angle=62)
rest = FLOOR + 0.004 + STACK
plate = rm.part("Follower", follower(rest), fixed, (0, Y, rest))
rm.pose(plate, "Low", move=(0, 0, -STACK))
# The spring hangs from the head. Built 0.40 long, squeezed while the magazine is full.
gap = TOP - 0.03 - (rest + 0.045)
coil = rm.part("Spring", [rp.coil(0.25, -0.08, 5, 0.017, "Chrome", None, (0, Y, TOP - 0.025), per_turn=20, sides=6)], fixed, (0, Y, TOP - 0.025))
coil.scale = (1, 1, gap / 0.40)
rm.pose(coil, "Low", scale=(1, 1, (gap + STACK) / 0.40))
flap = rm.part("Gate", gate(), fixed, (0, Y - 0.46, FLOOR + 0.17))
rm.pose(flap, "Open", turn=(1, 0, 0, -78))
rm.socket("Muzzle_0", (0, Y - 0.93, FLOOR - 0.10), fixed, (0, -1, -0.35))
rm.finish("weapons/cap_mines", {"rear": (150, 24, 1.0), "chase": (180, 40, 1.0), "side": (90, 8, 1.0), "front": (-30, 22, 1.0)}, act_views={"open": (155, 14, 1.3), "low": (120, -18, 1.0)})
