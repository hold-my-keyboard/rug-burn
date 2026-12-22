# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Torch: a camping gas cartridge with valve and gauge feeds a plumber's burner in a heat shield.

tools/game model weapons/torch --preview
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import wlib  # noqa: E402
import wparts  # noqa: E402
import wrig  # noqa: E402
import wview  # noqa: E402
from wlib import BACK, gear_outline, sector  # noqa: E402

AXIS = wrig.PIVOT.z
TIP = wrig.REACH - 0.012
RED, CREAM, YELLOW, BLACK = "EnamelMetal#c4261d", "EnamelMetal#f3ead2", "EnamelMetal#f5b822", "BlackPlastic"
# For what is too small for enamel, see `wparts.SHELL_RED`.
MOULDED = "ColorPlastic#c4261d"
CAN_Y, CAN_R = -0.46, 0.285
DIAL, DIAL_R = wlib.Vector((0, -0.585, 0.835)), 0.148  # middle of the gauge
DIAL_FACE = wlib.Vector((0, -math.cos(math.radians(24)), math.sin(math.radians(24))))
TRAVEL = 0.015  # also in asset_gen::weapons

rig = wrig.primary()


def carriage(m):
    wparts.turntable(m, slot="ZincAlloy", hole=0.28, radius=0.45, bolt_slot="Brass")
    m.both_sides(lambda: wparts.cheek(m, RED, 0.215, thickness=0.06, foot=0.24, top=0.125))
    cartridge(m)
    valve(m)
    hose(m)
    matches(m)


def cartridge(m):
    """The squat red can in its cup, with a flame between two letters."""
    with m.at((0, CAN_Y, 0)):
        m.lathe("ZincAlloy", [(0.28, 0.07), (0.31, 0.07), (0.31, 0.155), (0.28, 0.155), (0.28, 0.07)], sides=40, round=0.01, steps=1)
        r = CAN_R
        m.lathe(RED, [(r - 0.015, 0.08), (r, 0.10), (r, 0.47), (0.262, 0.53), (0.205, 0.585), (0.12, 0.62), (0.08, 0.628)],
                sides=40, round=0.012, steps=1)
        m.lathe(CREAM, [(r + 0.003, 0.19), (r + 0.003, 0.435)], sides=40, band=True)
        for turn in (0, 180):
            for offset, letter in ((-37, "H"), (37, "T")):
                with m.at((0, 0, 0.312), rot=(0, 0, turn + offset)):
                    m.text(MOULDED, letter, 0.25, 0.022, rot=BACK, wrap=r + 0.004)
            with m.at(rot=(0, 0, turn)):
                # The label is lifted by the error of its level, the emblem has to stay on top.
                with m.at((0, -r - 0.004 - m.error, 0.2), rot=BACK):
                    flame(m)
        m.lathe("BrushedSteel", [(0.1, 0.6), (0.135, 0.612), (0.135, 0.64), (0.1, 0.65)], sides=28, round=0.006, steps=1)


def flame(m):
    """A flame from three nested drops."""
    for slot, scale, lift in ((RED, 1.0, 0.0), (YELLOW, 0.66, 0.008)):
        drop = [(0.0, 0.0), (0.055, 0.012), (0.088, 0.052), (0.09, 0.10), (0.066, 0.15), (0.05, 0.135), (0.034, 0.18),
                (0.004, 0.228), (-0.012, 0.17), (-0.046, 0.128), (-0.058, 0.142), (-0.086, 0.095), (-0.086, 0.05), (-0.055, 0.012)]
        m.prism(slot, [(x * scale, 0.008 * (1 - scale) + y * scale) for x, y in drop], 0.022, at=(0, 0, lift), bevel=0.004)


def valve(m):
    """Brass valve, black hand wheel, and the big gauge that looks at the driver."""
    with m.at((0, CAN_Y, 0)):
        m.lathe("Brass", [(0.085, 0.64), (0.085, 0.70)], sides=6, round=0.008, steps=1)
        m.lathe("Brass", [(0.058, 0.69), (0.058, 0.735), (0.07, 0.75), (0.07, 0.88), (0.045, 0.90)], sides=24, round=0.006, steps=1)
        m.rod("BrushedSteel", 0.022, (0, 0, 0.88), (0, 0, 1.0), sides=10)
        m.prism(BLACK, gear_outline(7, 0.088, 0.112, 0.62, 0.3), 0.055, at=(0, 0, 0.975), bevel=0.014, steps=1)
        m.lathe(MOULDED, [(0.045, 1.0), (0.045, 1.012), (0.03, 1.02)], sides=18)
        # Outlets: hose on the left, a safety valve with a ring on the right.
        m.rod("Brass", 0.036, (0, 0, 0.815), (-0.13, 0, 0.815), sides=16)
        m.lathe("Brass", [(0.05, 0.09), (0.05, 0.14)], at=(0, 0, 0.815), axis="-X", sides=6, round=0.006, steps=1)
        m.lathe("ZincAlloy", [(0.036, 0.0), (0.036, 0.09), (0.056, 0.10), (0.056, 0.15), (0.03, 0.17)], at=(0, 0, 0.815), axis="X",
                sides=18, round=0.005, steps=1)
    m.rod("Brass", 0.034, (0, CAN_Y, 0.8), DIAL - DIAL_FACE * 0.02, sides=14)
    dial(m)


def dial(m):
    r = DIAL_R
    with m.at(DIAL, axis=DIAL_FACE):
        m.lathe("Brass", [(r * 0.8, -0.045), (r, -0.03), (r, 0.032), (r - 0.018, 0.032), (r - 0.018, 0.0)], sides=36, round=0.006, steps=1)
        # Coarse levels close the housing with a lid: lift the face above it.
        face = m.error
        m.rod(CREAM, r - 0.014, (0, 0, -0.02), (0, 0, 0.004 + face), sides=32)
        # Green, yellow, red from cold to hot, in the direction in which the needle turns.
        start = NEEDLE_REST
        for slot, sweep in (("ColorPlastic#3a9c46", 126), (YELLOW, 63), (RED, 63)):
            m.prism(slot, sector(r * 0.56, r * 0.80, start - sweep, start, max(3, sweep // 16)), 0.012, at=(0, 0, 0.006 + face))
            start -= sweep
        m.rod("Gunmetal", 0.024, (0, 0, 0), (0, 0, 0.024 + face), sides=14, round=0.005)


NEEDLE_REST = 216  # degrees in the plane of the dial, x to the right


def pointer(m):
    a = math.radians(NEEDLE_REST)
    with m.at(DIAL + DIAL_FACE * (0.0165 + m.error), axis=DIAL_FACE):
        x, y, r = math.cos(a), math.sin(a), DIAL_R
        needle = [(-y * 0.017 - x * 0.035, x * 0.017 - y * 0.035), (y * 0.017 - x * 0.035, -x * 0.017 - y * 0.035),
                  (x * r * 0.74 + y * 0.004, y * r * 0.74 - x * 0.004), (x * r * 0.74 - y * 0.004, y * r * 0.74 + x * 0.004)]
        m.prism(BLACK, needle, 0.012)


def hose(m):
    """From the valve in a wide bow to the pivot, the only place that stays put when the gun tilts."""
    start, end = (-0.13, CAN_Y, 0.815), (-0.285, 0, AXIS)
    path = wlib.smooth_path([start, (-0.25, CAN_Y + 0.005, 0.815), (-0.395, CAN_Y + 0.09, 0.765), (-0.462, -0.2, 0.62),
                             (-0.43, -0.055, 0.49), (-0.36, -0.005, AXIS), end], 6)
    m.sweep("TireRubber", path, 0.038, sides=12)
    m.lathe("Brass", [(0.046, 0.0), (0.046, 0.07)], at=(-0.135, CAN_Y, 0.815), axis="-X", sides=16, round=0.006, steps=1)
    m.lathe("Brass", [(0.082, 0), (0.082, 0.04), (0.05, 0.05), (0.05, 0.105)], at=(-0.245, 0, AXIS), axis="-X", sides=20, round=0.006, steps=1)


def matches(m):
    """A box of matches on the right, for days when the pilot light goes out."""
    with m.at((0.408, -0.39, 0.0), rot=(0, 0, -14)):
        m.box("ZincAlloy", (0.15, 0.24, 0.03), at=(-0.01, 0.01, 0.115), bevel=0.006, steps=1)
        m.box("ColorPlastic#efb92e", (0.125, 0.205, 0.215), at=(0, 0, 0.23), bevel=0.006, steps=1)
        m.box("ColorPlastic#5b2f22", (0.134, 0.19, 0.075), at=(0, 0, 0.255), bevel=0.004, steps=1)
        m.box("InteriorDark", (0.1, 0.18, 0.02), at=(0, 0, 0.332), bevel=0.0)
        for x, y, lean, turn, top in ((-0.022, -0.06, 7, 0, 0.50), (0.024, -0.02, 9, 200, 0.475), (-0.02, 0.022, 6, 80, 0.52),
                                      (0.022, 0.06, 12, 140, 0.49)):
            with m.at((x, y, 0.31), rot=(0, 0, turn)):
                with m.at(rot=(lean, 0, 0)):
                    m.box("PineRaw", (0.031, 0.031, top - 0.31), at=(0, 0, (top - 0.31) / 2), bevel=0.0)
                    m.ball(MOULDED, 0.029, at=(0, 0, top - 0.305), sides=10, scale=(1, 1, 1.35))


def burner(m):
    """Tilts with the gun: brass body, air collar, tube, heat shield."""
    m.both_sides(lambda: wparts.trunnion(m, 0.09, 0.24, radius=0.05))
    with m.at((0, 0, AXIS)):
        m.lathe("Brass", [(0.055, -0.12), (0.1, -0.1), (0.105, 0.09), (0.08, 0.11), (0.08, 0.16)], axis="Y", sides=6, phase=30,
                round=0.01, steps=1)
        m.lathe("BrushedSteel", [(0.035, -0.135), (0.05, -0.13), (0.05, -0.11)], axis="Y", sides=18)
        m.gear(MOULDED, 14, 0.092, 0.104, 0.05, at=(0, 0.185, 0), axis="Y", bevel=0.006)
        m.lathe("ZincAlloy", [(0.088, 0.21), (0.088, 0.36), (0.066, 0.385)], axis="Y", sides=28, round=0.006, steps=1)
        for at, out in wlib.around((0, 0.29, 0), 0.0855, 6, "Y"):
            m.rod("InteriorDark", 0.028, at - out * 0.01, at + out * 0.005, sides=12)
        m.rod("BrushedSteel", 0.064, (0, 0.37, 0), (0, 0.86, 0), sides=24)
        for y in (0.45, 0.62):
            m.lathe("Brass", [(0.074, y), (0.074, y + 0.03)], axis="Y", sides=24, round=0.006, steps=1)
        bell = [(0.06, 0.84), (0.072, 0.84), (0.085, 0.90), (0.142, 1.02), (0.149, 1.05), (0.149, 1.215)]
        m.lathe("BrushedSteel", bell, axis="Y", sides=32)
        shield(m)
        pilot(m)


def shield(m):
    """Two rings and eight steel strips around the nozzle, so that nobody burns his fingers."""
    inner, outer = 0.186, 0.206
    for y0, y1 in ((0.70, 0.78), (1.06, 1.11), (1.42, 1.5)):
        m.lathe("ZincAlloy", [(inner - 0.012, y0), (outer + 0.006, y0), (outer + 0.006, y1), (inner - 0.012, y1), (inner - 0.012, y0)],
                axis="Y", sides=32, round=0.007, steps=1)
    for k in range(8):
        strip = sector(inner, outer - 0.002, 45 * k + 9, 45 * k + 36, 3)
        m.prism("BrushedSteel", strip, 0.7, at=(0, 1.1, 0), rot=BACK, bevel=0.0)
    # Three legs hold it on the tube.
    for at, out in wlib.around((0, 0.74, 0), 0.12, 3, "Y", phase=90):
        m.rod("ZincAlloy", 0.02, at - out * 0.07, at + out * 0.075, sides=8)


def pilot(m):
    """A thin copper pipe along the top with the little blue flame that lights the big one."""
    path = wlib.smooth_path([(0, 0.03, 0.09), (0, 0.05, 0.16), (0, 0.15, 0.215), (0, 0.4, 0.238), (0, 0.8, 0.24), (0, 1.36, 0.24)], 5)
    m.sweep("Copper", path, 0.0175, sides=8)
    m.lathe("Brass", [(0.028, 1.34), (0.028, 1.44), (0.018, 1.46)], at=(0, 0, 0.24), axis="Y", sides=12, round=0.004, steps=1)
    for y in (0.74, 1.085):
        m.box("ZincAlloy", (0.07, 0.035, 0.045), at=(0, y, 0.226), bevel=0.006, steps=1)


def pilot_flame(m):
    with m.at((0, 0, AXIS + 0.24)):
        m.lathe("EnergyGlow", [(0.006, 1.452), (0.021, 1.485), (0.019, 1.515), (0.009, 1.56), (0.001, TIP)], axis="Y", sides=10)


def nozzle(m):
    """The bell that gets red hot, in a node of its own so that it can glow with the heat."""
    with m.at((0, 0, AXIS)):
        tip = [(0.13, 1.2), (0.151, 1.2), (0.151, TIP - 0.02), (0.163, TIP), (0.135, TIP), (0.13, 1.3), (0.13, 1.2)]
        m.lathe("HotMetal", tip, axis="Y", sides=32)
        # The brass star the gas comes through, deep inside.
        m.prism("Brass", gear_outline(8, 0.05, 0.118, 0.45, 0.2), 0.03, at=(0, 1.4, 0), rot=BACK)
        m.rod("InteriorDark", 0.128, (0, 1.36, 0), (0, 1.385, 0), sides=24)


wrig.node("Ring", wparts.ring, rig.base)
wrig.node("Carriage", carriage, rig.yaw)
needle = wrig.empty("Needle", DIAL, rig.yaw, axis=DIAL_FACE)
wrig.node("Pointer", pointer, needle)
wrig.node("Burner", burner, rig.recoil)
wrig.node("Hot_Nozzle", nozzle, rig.recoil)
wrig.node("Pilot", pilot_flame, rig.recoil)
wrig.report("torch", limits=(1.7, 1.5, 3.0), recoil=TRAVEL)
wrig.export("torch")
wview.pictures("torch")
