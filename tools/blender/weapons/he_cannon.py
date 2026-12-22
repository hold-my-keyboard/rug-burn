# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""HE cannon: a fat gun turned from pipe fittings, with a shield and a rack of shells on the back.

tools/game model weapons/he_cannon --preview
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import wlib  # noqa: E402
import wparts  # noqa: E402
import wrig  # noqa: E402
import wview  # noqa: E402
from wlib import BACK, SIDE, circle, gear_outline, hull, rounded, sector  # noqa: E402

AXIS = wrig.PIVOT.z
TIP = wrig.REACH - 0.01
BORE = (0.09, 0.125, 0.2)  # muzzle brake: radius of the hole, of its liner, of the rings
GREEN, CREAM = "EnamelMetal#5f7436", "ColorPlastic#efe6cd"
RACK_Y, RACK_X = -0.62, (-0.39, -0.195, 0.0, 0.195, 0.39)
CYLINDER = (0.108, AXIS + 0.232)  # x and z of the recoil cylinders
TRAVEL = 0.2  # also in asset_gen::weapons

rig = wrig.primary()


def carriage(m):
    """Turntable, cheeks, shield, handwheel and the shell rack: all that turns but does not tilt."""
    # Open in front for the trough of a gun that looks down, behind for the breech of a raised one.
    wparts.turntable(m, hole=0.29, radius=0.45, gaps=[(90, 0.236), (270, 0.2)])

    def side():
        wparts.cheek(m, GREEN, 0.30, thickness=0.07, foot=0.27, top=0.13)
        for y, z in ((-0.16, 0.2), (0.16, 0.2), (0.0, 0.215)):
            m.bolt("BrushedSteel", (0.335, y, z), "X", 0.028, 0.02)
        # Shield: one plate on each side of the barrel, leaning back, on two brackets. It stays inside
        # 0.5, a tank turret has a rolled rim there.
        with m.at((0, 0.265, 0.15), rot=(9, 0, 0)):
            plate = rounded([(0.265, 0.0), (0.44, 0.0), (0.48, 0.07), (0.48, 0.6), (0.408, 0.79), (0.33, 0.79),
                             (0.265, 0.71)], 0.03, 2)
            m.prism(GREEN, plate, 0.036, rot=BACK, bevel=0.012)
            for x, z in ((0.296, 0.05), (0.296, 0.67), (0.436, 0.12), (0.436, 0.58), (0.39, 0.735)):
                m.rivet("BrushedSteel", (x, 0.018, z), "Y", 0.02, 0.016)
                m.rivet("BrushedSteel", (x, -0.018, z), "-Y", 0.02, 0.016)
            # A rolled rim stiffens the outer edge.
            m.sweep(GREEN, [(0.436, 0, 0.008), (0.474, 0, 0.074), (0.474, 0, 0.598), (0.402, 0, 0.782), (0.334, 0, 0.782)],
                    0.028, sides=8)
        for z in (0.24, 0.40):
            m.box("ZincAlloy", (0.045, 0.16, 0.035), at=(0.315, 0.2, z), bevel=0.008, steps=1)

    m.both_sides(side)
    # Vision slit on the left, two letters on the right of the shield.
    with m.at((0, 0.265, 0.15), rot=(9, 0, 0)):
        m.box("InteriorDark", (0.14, 0.05, 0.035), at=(-0.367, 0, 0.55), bevel=0.0)
        m.box("BrushedSteel", (0.17, 0.03, 0.016), at=(-0.367, 0.02, 0.583), bevel=0.004, steps=1)
        m.text(CREAM, "HE", 0.128, 0.016, at=(0.378, 0.022, 0.38), rot=(90, 0, 180))
    handwheel(m)
    rack(m)


def handwheel(m):
    """Elevation wheel on the left cheek with its pinion."""
    x, y, z = -0.445, -0.13, 0.34
    m.rod("BrushedSteel", 0.026, (-0.26, y, z), (x - 0.02, y, z), sides=12)
    m.lathe("Brass", [(0.055, 0), (0.055, 0.05)], at=(-0.34, y, z), axis="-X", sides=16, round=0.008, steps=1)
    ring = [wlib.Vector((x, y + 0.115 * math.cos(a), z + 0.115 * math.sin(a)))
            for a in (math.tau * k / 20 for k in range(20))]
    m.sweep("Gunmetal", ring, 0.018, sides=6, closed=True)
    for k in range(3):
        a = math.radians(90 + 120 * k)
        m.rod("Gunmetal", 0.014, (x, y, z), (x, y + 0.115 * math.cos(a), z + 0.115 * math.sin(a)), sides=8)
    m.rod("Gunmetal", 0.032, (x - 0.02, y, z), (x + 0.025, y, z), sides=14, round=0.006)
    m.rod("ColorPlastic#b3231c", 0.022, (x - 0.09, y + 0.115, z), (x, y + 0.115, z), sides=12, round=0.009)


def rack(m):
    """A tray behind the ring with five shells, held together by an old watch strap."""
    y = RACK_Y
    tray = rounded([(-0.38, y - 0.112), (0.38, y - 0.112), (0.5, y - 0.03), (0.5, y + 0.1), (0.3, y + 0.17), (-0.3, y + 0.17), (-0.5, y + 0.1), (-0.5, y - 0.03)],
                   0.03, 2)
    m.prism(GREEN, tray, 0.04, at=(0, 0, 0.07), bevel=0.01)
    back = rounded([(-0.42, 0.055), (0.42, 0.055), (0.42, 0.19), (0.36, 0.25), (-0.36, 0.25), (-0.42, 0.19)], 0.02, 2)
    m.prism(GREEN, back, 0.03, at=(0, y - 0.108, 0), rot=BACK, bevel=0.009)
    m.text(CREAM, "BOOM", 0.185, 0.02, at=(0, y - 0.125, 0.148), rot=BACK)
    for x in (-0.345, 0.345):
        m.bolt("BrushedSteel", (x, y - 0.123, 0.12), "-Y", 0.024, 0.016)
    for x in (-0.272, 0.272):
        m.box("Gunmetal", (0.09, 0.22, 0.035), at=(x, -0.43, 0.108), bevel=0.008, steps=1)
        m.bolt("ZincAlloy", (x, -0.375, 0.125), "Z", 0.026, 0.05)
        m.bolt("ZincAlloy", (x, -0.49, 0.125), "Z", 0.026, 0.02)
    for x in RACK_X:
        m.lathe("BlackPlastic", [(0.05, 0.085), (0.096, 0.085), (0.096, 0.115), (0.05, 0.115), (0.05, 0.085)],
                at=(x, y, 0), sides=20, round=0.006, steps=1)
        shell(m, (x, y, 0.09))
    strap = hull([p for x in (RACK_X[0], RACK_X[-1]) for p in circle(0.099, 14, center=(x, y))])
    m.band("Leather", strap, 0.016, 0.062, at=(0, 0, 0.36))
    m.box("Brass", (0.085, 0.02, 0.095), at=(0.098, y - 0.1, 0.36), bevel=0.006, steps=1)
    m.box("Leather", (0.05, 0.03, 0.055), at=(0.098, y - 0.102, 0.36), bevel=0.004, steps=1)
    m.rod("Brass", 0.009, (0.07, y - 0.12, 0.36), (0.15, y - 0.12, 0.36), sides=6)


def shell(m, at):
    """One round, standing: brass case, steel body, red nose."""
    m.lathe("Brass", [(0.081, 0.0), (0.081, 0.018), (0.07, 0.026), (0.07, 0.034), (0.077, 0.045), (0.077, 0.30),
                      (0.07, 0.315)], at=at, sides=16)
    m.lathe("BrushedSteel", [(0.068, 0.3), (0.068, 0.375), (0.066, 0.385)], at=at, sides=18)
    wparts.shell_nose(m, (wparts.SHELL_RED, "Brass"), 0.0685, 0.38, at=at)


def cradle(m):
    """The trough the barrel slides in, with two recoil cylinders on top."""
    trough = sector(0.172, 0.209, 168, 372, 18)
    m.prism(GREEN, trough, 0.57, at=(0, 0.295, AXIS), rot=BACK, bevel=0.01)
    for y in (0.0, 0.575):
        band = [(0.17, y), (0.216, y), (0.216, y + 0.06), (0.17, y + 0.06), (0.17, y)]
        m.lathe("Gunmetal", band, at=(0, 0, AXIS), axis="Y", sides=34, round=0.008, steps=1)
    x, z = CYLINDER

    def side():
        wparts.trunnion(m, 0.19, 0.375, radius=0.055)
        m.lathe("BrushedSteel", [(0.05, -0.07), (0.06, -0.055), (0.06, 0.60)], at=(x, 0, z), axis="Y", sides=22, round=0.006, steps=1)
        m.lathe("Brass", [(0.032, 0.56), (0.068, 0.56), (0.068, 0.625), (0.032, 0.625), (0.032, 0.56)], at=(x, 0, z),
                axis="Y", sides=22, round=0.008, steps=1)
        m.lathe("Brass", [(0.03, -0.1), (0.066, -0.075), (0.066, -0.03)], at=(x, 0, z), axis="Y", sides=22, round=0.006, steps=1)
        m.box("Gunmetal", (0.1, 0.058, 0.1), at=(x * 0.92, 0.03, z - 0.045), bevel=0.012, steps=1)
        m.box("Gunmetal", (0.1, 0.058, 0.1), at=(x * 0.92, 0.605, z - 0.045), bevel=0.012, steps=1)
        m.rivet("BrushedSteel", (x * 1.02, 0.03, z + 0.058), "Z", 0.016, 0.012)

    m.both_sides(side)
    m.box("Gunmetal", (0.13, 0.05, 0.03), at=(0, 0.605, z - 0.03), bevel=0.008, steps=1)
    # Toothed arc of the elevation gear, on the left, in line with the pinion.
    arc = [p for p in gear_outline(40, 0.205, 0.228) if 185 < math.degrees(math.atan2(p[1], p[0])) % 360 < 330]
    inner = [(0.17 * px / math.hypot(px, py), 0.17 * py / math.hypot(px, py)) for px, py in reversed(arc)]
    m.prism("Brass", arc + inner, 0.035, at=(-0.236, 0, AXIS), rot=SIDE, bevel=0.004)


def gun(m):
    """Everything that slides back: barrel, brake, breech, the rods of the recoil cylinders."""
    barrel = [(0.168, -0.12), (0.168, 0.66), (0.156, 0.675), (0.148, 0.98), (0.148, 1.2)]
    m.lathe("BrushedSteel", barrel, at=(0, 0, AXIS), axis="Y", sides=34, round=0.006, steps=1)
    # A brass coupling, as plumbers use them, joins the front half to it.
    with m.at((0, 0, AXIS)):
        m.lathe("Brass", [(0.176, 1.06), (0.19, 1.075), (0.19, 1.15), (0.176, 1.165)], axis="Y", sides=6, phase=30)
        m.lathe("Brass", [(0.166, 1.02), (0.166, 1.06)], axis="Y", sides=32, round=0.006, steps=1)
        m.lathe("TrimPaint", [(0.158, 0.74), (0.158, 0.80)], axis="Y", sides=34, band=True)
        brake(m)
    lug(m)
    breech(m)


def brake(m):
    """Muzzle brake: three rings joined by a roof and a floor, open at the sides."""
    bore, wall, out = BORE
    m.lathe("InteriorDark", [(bore + 0.005, 1.18), (bore + 0.005, 1.22)], axis="Y", sides=20)
    for y0, y1, r in ((1.18, 1.245, out - 0.012), (1.34, 1.385, out), (1.49, TIP, out)):
        ring = [(wall - 0.01, y0), (r, y0, 0.014), (r, y1, 0.014), (wall - 0.01, y1), (wall - 0.01, y0)]
        m.lathe("ZincAlloy", ring, axis="Y", sides=32, steps=2)
    for start in (52, 232):
        cover = sector(wall - 0.008, out - 0.012, start, start + 76, 8)
        m.prism("ZincAlloy", cover, 0.34, at=(0, 1.38, 0), rot=BACK, bevel=0.01)


def hot_bore(m):
    """The liner behind the slots of the brake and its lip in front. It glows after a few quick shots."""
    bore, wall, _ = BORE
    with m.at((0, 0, AXIS)):
        tube = [(bore, 1.17), (wall, 1.17), (wall, TIP - 0.04), (0.15, TIP - 0.04), (0.15, TIP + 0.004), (bore, TIP + 0.004), (bore, 1.17)]
        m.lathe("HotMetal", tube, axis="Y", sides=28)


def lug(m):
    """The clamp on the barrel that carries the piston rods and their springs."""
    x, z = CYLINDER
    ring = [(0.14, 0.93), (0.182, 0.93), (0.182, 1.0), (0.14, 1.0), (0.14, 0.93)]
    m.lathe("Gunmetal", ring, at=(0, 0, AXIS), axis="Y", sides=34, round=0.008, steps=1)

    def side():
        m.box("Gunmetal", (0.115, 0.07, 0.13), at=(x * 0.95, 0.965, z - 0.05), bevel=0.02, steps=2)
        m.rod("Chrome", 0.027, (x, 0.45, z), (x, 0.99, z), sides=14)
        m.bolt("Brass", (x, 1.0, z), "Y", 0.042, 0.03)
        m.spring("BrushedSteel", 0.042, 0.0095, (x, 0.60, z), (x, 0.935, z), 7, per_turn=10, sides=5)

    m.both_sides(side)


def breech(m):
    block = rounded([(-0.255, -0.09), (-0.19, -0.165), (-0.03, -0.165), (-0.03, 0.165), (-0.255, 0.165)], 0.025, 2)
    m.prism("Gunmetal", block, 0.35, at=(0, 0, AXIS), rot=SIDE, bevel=0.025, steps=2)
    with m.at((0, 0, AXIS)):
        # Round door with a lever, the one thing the crew touches.
        m.lathe("BrushedSteel", [(0.125, 0.25), (0.125, 0.272), (0.11, 0.285)], axis="-Y", sides=32, round=0.006, steps=1)
        m.lathe("Brass", [(0.052, 0.28), (0.052, 0.3), (0.036, 0.312)], axis="-Y", sides=20)
        m.ring_of(lambda p: m.bolt("Gunmetal", p, "-Y", 0.017, 0.012), (0, -0.285, 0), "Y", 0.088, 6)
        # The lever lies flat on the door, or it would hit the shells when the gun kicks back.
        m.rod("Chrome", 0.02, (-0.075, -0.287, -0.075), (0.06, -0.287, 0.06), sides=10)
        m.rod("ColorPlastic#b3231c", 0.025, (0.045, -0.287, 0.045), (0.1, -0.287, 0.1), sides=12, round=0.01)
        for sx in (-1, 1):
            m.box("ZincAlloy", (0.02, 0.05, 0.2), at=(sx * 0.178, -0.14, 0.02), bevel=0.006, steps=1)


wrig.node("Ring", wparts.ring, rig.base)
wrig.node("Carriage", carriage, rig.yaw)
wrig.node("Cradle", cradle, rig.pitch)
wrig.node("Gun", gun, rig.recoil)
wrig.node("Hot_Bore", hot_bore, rig.recoil)
wrig.report("he_cannon", limits=(1.7, 1.5, 3.0), recoil=TRAVEL)
wrig.export("he_cannon")
wview.pictures("he_cannon")
