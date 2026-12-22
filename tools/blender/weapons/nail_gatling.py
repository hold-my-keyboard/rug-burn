# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Nail gatling: six brass tubes turned by a hobby motor and a rubber band, fed from a tin of nails.

tools/game model weapons/nail_gatling --preview
"""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import wlib  # noqa: E402
import wparts  # noqa: E402
import wrig  # noqa: E402
import wview  # noqa: E402
from wlib import BACK, SIDE, around, circle, holed, hull, rounded  # noqa: E402

AXIS = wrig.PIVOT.z
TIP = wrig.REACH - 0.02
ORANGE, CREAM = "ColorPlastic#e86f1a", "ColorPlastic#f1e7cf"
BLUE, RED = "ColorPlastic#2f6fb7", "ColorPlastic#c4261b"
BARREL, CLUSTER = 0.058, 0.148  # radius of a tube, and of the circle they stand on
HUB = 0.222
HOT = 1.24  # from here on the barrels are steel that glows with the heat
CAN, CAN_AT, CAN_Z = 0.315, -0.09, (0.75, 1.15)  # radius, y, bottom and top
MOTOR, MOTOR_AT = 0.135, (0.315, 0.79)  # radius, (x, z)
BELT_Y = 0.333
PLATE_Y = 0.42

rig = wrig.primary()
barrels = wrig.empty("Spin_Z_Barrels", (0, 0.9, AXIS), rig.recoil)
pulley = wrig.empty("Spin_Z_Pulley", (MOTOR_AT[0], BELT_Y, MOTOR_AT[1]), rig.recoil)


def yoke(m):
    # Open in front, where the bearing plate goes when the gun looks down.
    wparts.turntable(m, hole=0.25, gaps=[(90, 0.236)])

    def side():
        wparts.cheek(m, "ZincAlloy", 0.335, thickness=0.075, foot=0.24)
        m.box("ZincAlloy", (0.1, 0.36, 0.05), at=(0.33, 0, 0.165), bevel=0.012)
        for y in (-0.13, 0.13):
            m.screw("BrushedSteel", (0.373, y, 0.24), "X", 0.03, 0.018)

    m.both_sides(side)


def receiver(m):
    m.both_sides(lambda: wparts.trunnion(m, 0.18, 0.415, radius=0.055))
    # Housing: cut away below so that the tail clears the plate when the gun looks up.
    shape = rounded([(-0.31, 0.40), (-0.17, 0.27), (0.12, 0.27), (0.12, 0.63), (-0.31, 0.63)], 0.03, 2)
    m.prism("ZincAlloy", shape, 0.44, rot=SIDE, bevel=0.03, steps=2)
    m.lathe("ZincAlloy", [(0.235, 0.05), (0.235, 0.235), (0.21, 0.262)], at=(0, 0, AXIS), axis="Y", sides=40, round=0.01)
    m.lathe("BrushedSteel", [(0.13, 0.24), (0.215, 0.24), (0.215, 0.282), (0.13, 0.282), (0.13, 0.24)],
            at=(0, 0, AXIS), axis="Y", sides=40, round=0.006, steps=1)

    def cover():
        flap = rounded([(-0.275, 0.415), (-0.16, 0.305), (0.09, 0.305), (0.09, 0.6), (-0.275, 0.6)], 0.03, 2)
        m.prism(ORANGE, flap, 0.03, at=(0.225, 0, 0), rot=SIDE, bevel=0.01)
        for y, z in ((-0.245, 0.57), (0.06, 0.57), (0.06, 0.335), (-0.15, 0.335)):
            m.screw("BrushedSteel", (0.238, y, z), "X", 0.026, 0.016, turn=30)
        for k in range(4):
            m.box("InteriorDark", (0.012, 0.018, 0.12), at=(0.2385, -0.205 + 0.045 * k, 0.5), rot=(-14, 0, 0), bevel=0.0)

    m.both_sides(cover)
    # Battery across the tail in a black cradle, with the switch below it.
    m.box("BlackPlastic", (0.46, 0.07, 0.17), at=(0, -0.32, 0.55), bevel=0.015)
    for x in (-0.225, 0.225):
        m.box("BlackPlastic", (0.035, 0.18, 0.18), at=(x, -0.365, 0.588), bevel=0.02)
        m.box("Copper", (0.012, 0.09, 0.1), at=(x * 0.91, -0.395, 0.58), bevel=0.0)
    wparts.battery(m, (-0.19, -0.4, 0.585), (0.155, -0.4, 0.585), radius=0.085)
    m.lathe("TaillightLens", [(0.026, -0.01), (0.026, 0.02), (0.014, 0.034)], at=(0.14, -0.355, 0.475), axis="-Y", sides=14)
    m.rod("Chrome", 0.016, (-0.12, -0.34, 0.482), (-0.12, -0.385, 0.462), sides=10, round=0.006, radius2=0.022)


def nail_can(m):
    lo, hi = CAN_Z
    at = (0, CAN_AT, 0)
    # Funnel into the receiver, then the tin: rolled rims, two beads, a printed band.
    m.lathe("BrushedSteel", [(0.13, 0.6), (0.13, 0.66), (0.26, 0.76), (0.13, 0.77)], at=at, sides=32, round=0.01)
    m.lathe("ZincAlloy", [(0.15, 0.625), (0.15, 0.655)], at=at, sides=32, round=0.006, steps=1)
    r = CAN
    m.lathe("BrushedSteel", [
        (r - 0.03, lo - 0.01), (r + 0.012, lo - 0.01, 0.01), (r + 0.012, lo + 0.022, 0.01), (r, lo + 0.03),
        (r, lo + 0.05), (r + 0.01, lo + 0.06), (r, lo + 0.07), (r, hi - 0.07), (r + 0.01, hi - 0.06), (r, hi - 0.05),
        (r, hi - 0.02), (r + 0.012, hi - 0.012, 0.008), (r + 0.012, hi + 0.012, 0.01), (r - 0.018, hi + 0.012, 0.01),
        (r - 0.018, hi - 0.2), (0.0, hi - 0.2)], at=at, sides=36)
    band = [(r - 0.01, lo + 0.085), (r + 0.007, lo + 0.085), (r + 0.007, hi - 0.085), (r - 0.01, hi - 0.085), (r - 0.01, lo + 0.085)]
    m.lathe(ORANGE, band, at=at, sides=36, band=True)
    for z in (lo + 0.105, hi - 0.115):
        m.lathe(CREAM, [(r, z), (r + 0.011, z), (r + 0.011, z + 0.012), (r, z + 0.012), (r, z)], at=at, sides=36,
                band=True)
    for turn in (0, 180):
        with m.at((0, CAN_AT, (lo + hi) / 2), rot=(0, 0, turn)):
            m.text(CREAM, "NAILS", 0.2, 0.024, rot=BACK, wrap=r + 0.006)
    # Two clips hold the tin on the housing.
    for x in (-1, 1):
        m.box("BrushedSteel", (0.022, 0.09, 0.16), at=(x * 0.235, CAN_AT, 0.68), rot=(0, x * 38, 0), bevel=0.006)
    m.lathe("InteriorDark", [(r - 0.02, hi - 0.16), (r - 0.02, hi - 0.1)], at=at, sides=32)
    if m.level == 3:
        m.lathe("ZincAlloy", [(0.25, hi - 0.15), (0.24, hi + 0.14)], at=at, sides=8)
        return
    dice = random.Random(11)
    # The heads fill the tin without looking over its rim.
    count, spread = 19, CAN - 0.105
    for i in range(count):
        out = math.sqrt((i + 0.5) / count)
        turn = i * 137.508
        x, y = spread * out * math.cos(math.radians(turn)), spread * out * math.sin(math.radians(turn))
        lean = 8 * out + dice.uniform(-3, 3)
        height = hi + 0.17 - 0.07 * out + dice.uniform(-0.035, 0.035)
        with m.at((x, CAN_AT + y, hi - 0.12), rot=(0, 0, turn)):
            with m.at(rot=(0, lean, 0)):
                nail(m, height - hi + 0.12)


def nail(m, top):
    """A nail standing on its tip with its head at the height `top`."""
    m.lathe("ZincAlloy", [(0.021, 0), (0.021, top)], sides=6)
    m.lathe("BrushedSteel", [(0.021, top - 0.012), (0.05, top - 0.002), (0.05, top + 0.012)], sides=14)


def cluster(m):
    groove = (BELT_Y - 0.045, BELT_Y + 0.045)
    m.lathe("Gunmetal", [(HUB, 0.27), (HUB, groove[0]), (HUB - 0.022, groove[0] + 0.012), (HUB - 0.022, groove[1] - 0.012),
                         (HUB, groove[1]), (HUB, 0.47), (HUB - 0.03, 0.5)], at=(0, 0, AXIS), axis="Y", sides=40)
    for at, _ in around((0, 0, AXIS), CLUSTER, 6, "Y", phase=90):
        with m.at((at.x, 0, at.z)):
            m.lathe("Brass", [(0.036, 0.46), (BARREL, 0.46), (BARREL, HOT), (0.036, HOT), (0.036, 0.46)], axis="Y", sides=16)
            m.lathe("InteriorDark", [(0.038, 1.43), (0.038, 1.46)], axis="Y", sides=12)

    def petals(size, grow):
        return [((size + grow * math.cos(math.radians(6 * a))) * math.sin(math.radians(a)),
                 (size + grow * math.cos(math.radians(6 * a))) * math.cos(math.radians(a))) for a in range(0, 360, 8)]

    for y, depth in ((0.86, 0.07), (1.4, 0.08)):
        m.prism("BrushedSteel", petals(0.203, 0.022), depth, at=(0, y, AXIS), rot=BACK, bevel=0.01, steps=1)
        for at, _ in around((0, y + depth / 2, AXIS), 0.178, 6, "Y", phase=60):
            m.bolt("Gunmetal", at, "Y", 0.02, 0.016)
    m.rod("Gunmetal", 0.05, (0, 0.45, AXIS), (0, 1.42, AXIS), sides=16)
    m.lathe("ZincAlloy", [(0.07, 1.43), (0.07, 1.475), (0.055, 1.485)], at=(0, 0, AXIS), axis="Y", sides=6)
    m.ball("Chrome", 0.045, at=(0, 1.49, AXIS), sides=16)


def hot_tips(m):
    """The steel ends of the barrels: blued by many bursts, and red when the gun is about to overheat."""
    for at, _ in around((0, 0, AXIS), CLUSTER, 6, "Y", phase=90):
        with m.at((at.x, 0, at.z)):
            tip = [(0.036, HOT), (BARREL + 0.004, HOT), (BARREL + 0.004, 1.5), (BARREL + 0.011, 1.505), (BARREL + 0.011, 1.53),
                   (BARREL - 0.006, TIP), (0.042, TIP), (0.036, TIP - 0.012), (0.036, HOT)]
            m.lathe("HotMetal", tip, axis="Y", sides=16)


def drive(m):
    """Bearing plate, motor, rubber band and wires."""
    mx, mz = MOTOR_AT
    outline = hull(circle(0.3, 40) + circle(0.175, 28, center=(mx, mz - AXIS)))
    outline = [(x, max(y, -0.255)) for x, y in outline]  # flat below, to stay off the ring
    outer, inner = holed(outline, (0, 0), HUB + 0.012, 40)
    # Seen from behind (x right, y up), so depth runs towards the back.
    m.plate(ORANGE, outer, inner, 0.05, at=(0, PLATE_Y, AXIS), rot=BACK, bevel=0.012)
    for turn in (155, 228, 312):
        a = math.radians(turn)
        x, z = 0.262 * math.cos(a), AXIS + 0.262 * math.sin(a)
        m.rod("BrushedSteel", 0.024, (x, 0.2, z), (x, PLATE_Y + 0.02, z), sides=12)
        m.bolt("ZincAlloy", (x, PLATE_Y + 0.025, z), "Y", 0.034, 0.022)
    with m.at((mx, 0, mz)):
        body = [(MOTOR, 0.455), (MOTOR, 0.86), (MOTOR - 0.02, 0.885)]
        m.lathe("BrushedSteel", body, axis="Y", sides=32, round=0.012)
        m.lathe(BLUE, [(MOTOR + 0.007, 0.53), (MOTOR + 0.007, 0.8)], axis="Y", sides=32, band=True)
        for k in range(3):
            m.box("InteriorDark", (0.022, 0.07, 0.02), at=(0.075 * math.cos(k * 2.09), 0.87, 0.075 * math.sin(k * 2.09)), bevel=0)
        m.lathe("BlackPlastic", [(0.1, 0.87), (0.1, 0.925), (0.085, 0.94)], axis="Y", sides=28, round=0.008)
        m.rod("Brass", 0.04, (0, 0.93, 0), (0, 0.965, 0), sides=16, round=0.008)
        for x in (-0.055, 0.055):
            m.box("Copper", (0.014, 0.06, 0.05), at=(x, 0.955, 0), bevel=0)
        m.ring_of(lambda p: m.bolt("ZincAlloy", p, "-Y", 0.022, 0.016), (0, PLATE_Y - 0.025, 0), "Y", 0.105, 3, 40)
    # The rubber band runs over the hub and the pulley.
    loop = hull(circle(HUB - 0.002, 56) + circle(0.072, 28, center=(mx, mz - AXIS)))
    m.band("TireRubber", loop, 0.022, 0.062, at=(0, BELT_Y, AXIS), rot=BACK)
    for x, color, sag in ((-0.055, "BlackPlastic", 0.0), (0.055, RED, 0.035)):
        m.sweep(color, [(mx + x, 0.97, mz), (mx + x * 1.3, 1.03, mz + 0.05), (mx + x * 1.5, 0.99, mz + 0.14),
                        (mx + x, 0.75, mz + 0.18 + sag), (0.37 + sag, 0.42, 0.90 + sag), (0.40 + sag, 0.12, 0.74 + sag),
                        (0.36 + sag, -0.16, 0.66), (0.262, -0.36, 0.62 - sag)], 0.021, sides=8, smooth=6)


def motor_pulley(m):
    mx, mz = MOTOR_AT
    with m.at((mx, BELT_Y, mz)):
        m.lathe("ZincAlloy", [(0.1, -0.055), (0.1, -0.038), (0.07, -0.03), (0.07, 0.03), (0.1, 0.038), (0.1, 0.055)],
                axis="Y", sides=24)
        for k in range(3):
            a = math.radians(120 * k)
            m.rod("InteriorDark", 0.018, (0.06 * math.cos(a), -0.058, 0.06 * math.sin(a)),
                  (0.06 * math.cos(a), -0.04, 0.06 * math.sin(a)), sides=10)
        m.rod("Chrome", 0.024, (0, -0.085, 0), (0, 0.1, 0), sides=12, round=0.006)


wrig.node("Ring", wparts.ring, rig.base)
wrig.node("Yoke", yoke, rig.yaw)
wrig.node("Receiver", receiver, rig.pitch)
wrig.node("Can", nail_can, rig.pitch)
wrig.node("Cluster", cluster, barrels)
wrig.node("Hot_Tips", hot_tips, barrels)
wrig.node("Drive", drive, rig.recoil)
wrig.node("Pulley", motor_pulley, pulley)
wrig.report("nail_gatling", limits=(1.7, 1.5, 3.0), recoil=0.05)
wrig.export("nail_gatling")
wview.pictures("nail_gatling")
