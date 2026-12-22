# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Saw launcher: two rubber wheels grab a circular saw blade and throw it out between two rails.

tools/game model weapons/saw_launcher --preview
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import wlib  # noqa: E402
import wparts  # noqa: E402
import wrig  # noqa: E402
import wview  # noqa: E402
from wlib import BACK, SIDE, gear_outline, rounded, sector  # noqa: E402

AXIS = wrig.PIVOT.z
TIP = wrig.REACH - 0.012
# The small round parts are moulded, see `wparts.SHELL_RED`.
YELLOW, BLACK, CREAM, RED = "EnamelMetal#f2b51d", "BlackPlastic", "ColorPlastic#f3ead2", "ColorPlastic#d8341f"
BLADE = 0.40  # the loaded blade turns with the gun around the pivot, so it always fits through the ring
WHEEL = (0.232, 0.64, 0.2)  # x and y of a rubber wheel, radius
SPARE, SPARE_DIR = 0.37, wlib.Vector((0, -math.cos(math.radians(20)), math.sin(math.radians(20))))
SPARE_AT = wlib.Vector((0, -0.474, 0.475))
RAIL = 0.13  # half height of the rails
TRAVEL = 0.05  # also in asset_gen::weapons

rig = wrig.primary()


def carriage(m):
    wparts.turntable(m, slot=YELLOW, hole=0.29, radius=0.45, bolt_slot="BrushedSteel")
    m.both_sides(lambda: wparts.cheek(m, YELLOW, 0.262, thickness=0.065, foot=0.24, top=0.13))
    magazine(m)


def magazine(m):
    """Four spare blades on a spindle, held by a spring and a wing nut, facing backwards."""
    for x in (-0.2, 0.2):
        m.box(YELLOW, (0.09, 0.36, 0.045), at=(x, -0.53, 0.112), bevel=0.01, steps=1)
    for x in (-0.155, 0.155):
        m.sweep(BLACK, [(x * 1.3, -0.4, 0.12), (x * 1.3, -0.39, 0.25), (x * 0.36, -0.44, SPARE_AT.z - 0.02)], 0.034, sides=8, smooth=4)
    with m.at(SPARE_AT, axis=SPARE_DIR):
        m.lathe(BLACK, [(0.062, -0.035), (0.07, -0.03), (0.07, -0.01)], sides=20, round=0.004, steps=1)
        m.rod("BrushedSteel", 0.03, (0, 0, -0.03), (0, 0, 0.285), sides=14)
        for k in range(4):
            wparts.saw_blade(m, SPARE, 0.034, at=(0, 0, k * 0.045), axis="Z", phase=6 + 1.3 * k, painted=(1,) if k == 3 else ())
            if k < 3:
                m.lathe(BLACK, [(0.06, k * 0.045 + 0.016), (0.06, k * 0.045 + 0.03)], sides=16)
        m.lathe("ZincAlloy", [(0.066, 0.151), (0.066, 0.165)], sides=20, round=0.004, steps=1)
        m.spring("BrushedSteel", 0.045, 0.0105, (0, 0, 0.17), (0, 0, 0.215), 2, per_turn=12, sides=5)
        wing_nut(m)
    # Striped bumper: the first thing a pursuer sees.
    wparts.hazard_bar(m, 0.78, 0.125, 0.04, at=(0, -0.735, 0.118), rot=(90, 0, 0), stripe=0.107)
    m.both_sides(lambda: m.bolt("BrushedSteel", (0.2, -0.754, 0.118), "-Y", 0.026, 0.018))


def wing_nut(m):
    m.lathe("Brass", [(0.05, 0.212), (0.038, 0.262), (0.03, 0.27)], sides=16)
    wing = rounded([(0.02, 0.218), (0.062, 0.226), (0.128, 0.268), (0.122, 0.302), (0.085, 0.302), (0.02, 0.268)], 0.012, 1)
    for turn in (25, 205):
        with m.at(rot=(0, 0, turn)):
            m.prism("Brass", wing, 0.034, rot=(90, 0, 0), bevel=0.008)


def pins(m):
    """What tilts but does not kick: the shaft in two halves and its blocks. The blade leaves
    forwards between them, so nothing may cross there."""
    m.both_sides(lambda: (wparts.trunnion(m, 0.10, 0.295, radius=0.052),
                          m.box(YELLOW, (0.055, 0.2, 0.2), at=(0.155, 0, AXIS), bevel=0.016, steps=1)))


def hood(m):
    """The striped guard over the back of the blade, on two brackets on the cheeks. It stands still:
    the blade turns around the pivot, so it keeps its distance at every elevation."""
    with m.at((0, 0, AXIS)):
        for k in range(4):
            a = 74 + 14.5 * k
            m.prism(YELLOW if k % 2 == 0 else BLACK, sector(0.432, 0.464, a, a + 14.5, 3), 0.15, rot=SIDE, bevel=0.0)

        def bracket():
            arm = rounded([(0.3, 0.1), (0.3, 0.2), (0.1, 0.475), (0.06, 0.475), (0.06, 0.435), (0.235, 0.17), (0.235, 0.1)], 0.012, 1)
            m.prism(YELLOW, arm, 0.05, at=(0, -0.065, 0), rot=BACK, bevel=0.008)
            m.bolt("BrushedSteel", (0.268, -0.04, 0.15), "Y", 0.024, 0.014)
            m.bolt("BrushedSteel", (0.268, -0.09, 0.15), "-Y", 0.024, 0.014)

        m.both_sides(bracket)
        # Carrying handle.
        a, b = math.radians(84), math.radians(116)
        p = [(0, 0.46 * math.cos(a), 0.46 * math.sin(a)), (0, 0.53 * math.cos(a), 0.53 * math.sin(a)),
             (0, 0.53 * math.cos(b), 0.53 * math.sin(b)), (0, 0.46 * math.cos(b), 0.46 * math.sin(b))]
        m.sweep(BLACK, p, 0.026, sides=8, smooth=3)


def gun(m):
    """Kicks back: two rails with the wheels, one half on each side of the blade."""
    with m.at((0, 0, AXIS)):
        m.both_sides(lambda: half(m))


def half(m):
    y = WHEEL[1]
    plate = rounded([(-0.2, -0.09), (-0.12, -RAIL), (1.36, -RAIL), (TIP, -0.055), (TIP, 0.055), (1.36, RAIL), (-0.12, RAIL),
                     (-0.2, 0.09)], 0.015, 1)
    # A window for the wheel to reach through.
    for part in (wparts.clip(plate, y - 0.15, -1), wparts.clip(plate, y + 0.15, 1)):
        m.prism(YELLOW, part, 0.042, at=(0.062, 0, 0), rot=SIDE, bevel=0.007)
    for z in (0.017 - RAIL, RAIL - 0.017):
        m.box(YELLOW, (0.04, 0.36, 0.034), at=(0.062, y, z), bevel=0.0)
    # Slanted stripes on the front half, a polished runner inside where the blade slides.
    # From far away three broad ones do.
    count, step = (3, 0.187) if m.level == 3 else (5, 0.112)
    for k in range(count):
        base, wide = 0.835 + step * k, 0.52 * step
        stripe = [(base, -0.108), (base + wide, -0.108), (base + wide + 0.09, 0.108), (base + 0.09, 0.108)]
        m.prism(BLACK, stripe, 0.012, at=(0.0825, 0, 0), rot=SIDE)
    m.box("Chrome", (0.02, 1.2, 0.045), at=(0.038, 0.95, -0.03), bevel=0.005, steps=1)
    m.box("Chrome", (0.02, 0.6, 0.045), at=(0.038, 0.12, -0.03), bevel=0.005, steps=1)
    for at in ((0.36, 0.085), (0.36, -0.085)):
        m.bolt("BrushedSteel", (0.083, at[0], at[1]), "X", 0.024, 0.014)
    # Tip with a bright red band and a roller.
    m.box(RED, (0.056, 0.06, 2 * RAIL + 0.014), at=(0.064, 1.405, 0), bevel=0.008, steps=1)
    motor(m)


def motor(m):
    """The bracket with a motor whose shaft drives the rubber wheel below it."""
    x, y, _r = WHEEL
    arm = rounded([(0.05, y - 0.055), (x, y - 0.075), (x + 0.075, y - 0.03), (x + 0.075, y + 0.03), (x, y + 0.075), (0.05, y + 0.055)],
                  0.015, 1)
    m.prism("ZincAlloy", arm, 0.026, at=(0, 0, 0.082), bevel=0.006)
    m.prism("ZincAlloy", arm, 0.026, at=(0, 0, -0.082), bevel=0.006)
    m.lathe("BrushedSteel", [(0.084, 0.1), (0.084, 0.235), (0.07, 0.25)], at=(x, y, 0), sides=26, round=0.008, steps=1)
    m.lathe(CREAM, [(0.0855, 0.135), (0.0855, 0.195)], at=(x, y, 0), sides=26, band=True)
    m.lathe(BLACK, [(0.062, 0.25), (0.062, 0.268), (0.028, 0.275)], at=(x, y, 0), sides=20)
    m.rod("Chrome", 0.02, (x, y, -0.13), (x, y, 0.1), sides=10)
    m.bolt("Brass", (x, y, -0.10), "-Z", 0.036, 0.025)
    path = wlib.smooth_path([(x, y - 0.035, 0.262), (x, y - 0.1, 0.315), (x - 0.05, y - 0.25, 0.27), (0.1, 0.18, 0.18), (0.096, 0.09, 0.12)], 5)
    m.sweep(RED, path, 0.0165, sides=7)


def hot_motors(m):
    """The end bells of the two motors. Blade after blade is more than they were made for."""
    x, y, _r = WHEEL
    e = 0.6 * m.error  # with few corners the can below would poke through
    bell = [(0.0865 + e, 0.205), (0.0885 + e, 0.211), (0.0885 + e, 0.231 + e), (0.074, 0.249 + e), (0.055, 0.252 + e)]
    with m.at((0, 0, AXIS)):
        m.both_sides(lambda: m.lathe("HotMetal", bell, at=(x, y, 0), sides=26))


def wheel(side):
    """Soft rubber wheel; the bright spokes show how fast it turns."""
    def make(m):
        x, y, r = WHEEL
        with m.at((side * x, y, AXIS)):
            tyre = [(0.125, -0.052), (r - 0.012, -0.052), (r, -0.036), (r, 0.036), (r - 0.012, 0.052), (0.125, 0.052), (0.125, -0.052)]
            m.lathe("TireRubber", tyre, sides=36)
            m.lathe(RED, [(0.1, -0.044), (0.13, -0.044), (0.13, 0.044), (0.1, 0.044), (0.1, -0.044)], sides=28)
            m.rod("ZincAlloy", 0.05, (0, 0, -0.05), (0, 0, 0.05), sides=16)
            for k in range(5):
                a = 72 * k
                m.box(RED, (0.075, 0.034, 0.06), at=(0.076 * math.cos(math.radians(a)), 0.076 * math.sin(math.radians(a)), 0),
                      rot=(0, 0, a), bevel=0.0)
            # Tread blocks on the rim.
            m.prism("TireRubber", gear_outline(20, r - 0.004, r + 0.006, 0.6, 0.1), 0.05)
    return make


def loaded(m):
    """The blade that flies next, upright between the rails."""
    wparts.saw_blade(m, BLADE, 0.04, at=(0, 0, AXIS), axis="-X", phase=4)
    m.rod(BLACK, 0.055, (-0.03, 0, AXIS), (0.03, 0, AXIS), sides=16)


wrig.node("Ring", wparts.ring, rig.base)
wrig.node("Carriage", carriage, rig.yaw)
wrig.node("Hood", hood, rig.yaw)
wrig.node("Pins", pins, rig.pitch)
wrig.node("Gun", gun, rig.recoil)
wrig.node("Hot_Motors", hot_motors, rig.recoil)
wrig.node("Loaded", loaded, rig.recoil)
for name, side in (("L", -1), ("R", 1)):
    pivot = wrig.empty(f"Spin_Y_Wheel{name}", (side * WHEEL[0], WHEEL[1], AXIS), rig.recoil)
    wrig.node(f"Wheel{name}", wheel(side), pivot)
wrig.report("saw_launcher", limits=(1.7, 1.5, 3.0), recoil=TRAVEL)
wrig.export("saw_launcher")
wview.pictures("saw_launcher")
