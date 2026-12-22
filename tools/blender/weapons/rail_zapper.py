# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Rail zapper: copper wire on thread reels around two steel rails, fed by two fat capacitors.

tools/game model weapons/rail_zapper --preview
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import wlib  # noqa: E402
import wparts  # noqa: E402
import wrig  # noqa: E402
import wview  # noqa: E402
from wlib import BACK, SIDE, rounded, sector  # noqa: E402

AXIS = wrig.PIVOT.z
TIP = wrig.REACH - 0.01
HOT = 0.17  # length of the glowing ends of the rails
WOOD, WHITE, TEAL, BLUE = "PineRaw", "ColorPlastic#ece8dc", "EnamelMetal#168088", "ColorPlastic#1c55c8"
RED, BLACK, YELLOW = "ColorPlastic#c22a1f", "BlackPlastic", "EnamelMetal#f2b81a"
STAGES, FIRST, PITCH = 6, 0.30, 0.165  # reels, where they start, distance between them
CELL = (0.368, 0.33, 0.132, -0.668, -0.10)  # capacitor: x, z, radius, rear, front
TRAVEL = 0.10  # also in asset_gen::weapons

rig = wrig.primary()


def reel_radius(k):
    """The reels get smaller towards the muzzle."""
    return 0.205 - 0.0085 * k


def carriage(m):
    # Open in front, where the reels go when the gun looks down.
    wparts.turntable(m, slot=TEAL, hole=0.29, radius=0.45, bolt_slot="Brass", gaps=[(90, 0.19)])
    m.both_sides(lambda: wparts.cheek(m, TEAL, 0.222, thickness=0.05, foot=0.22, top=0.125))
    m.both_sides(lambda: capacitor(m))
    for side in (-1, 1):
        cables(m, side)
    # The rear bar joins the two shelves and carries the warning sign.
    m.box(TEAL, (0.72, 0.045, 0.07), at=(0, -0.7, 0.125), bevel=0.012, steps=1)
    warning(m)


def capacitor(m):
    """One can on its shelf: blue sleeve, bare end with vents at the rear, screws at the front."""
    x, z, r, back, front = CELL
    shelf = rounded([(x - 0.13, -0.735), (x + 0.02, -0.735), (x + 0.12, -0.63), (x + 0.12, -0.3), (x + 0.04, -0.12), (x - 0.13, -0.12)], 0.03, 2)
    m.prism(TEAL, shelf, 0.035, at=(0, 0, 0.142), bevel=0.01)
    for y in (-0.55, -0.235):
        m.prism(TEAL, [(-0.1, -0.16), (0.1, -0.16), (0.125, -0.05), (0.07, -0.1), (-0.07, -0.1), (-0.125, -0.05)], 0.07,
                at=(x, y, z), rot=BACK, bevel=0.008)
        hose_clamp(m, (x, y, z), r)
    can = [(r - 0.012, back), (r, back + 0.012), (r, front - 0.07), (r - 0.012, front - 0.055), (r - 0.012, front - 0.045),
           (r, front - 0.03), (r, front)]
    m.lathe(BLUE, can, at=(x, 0, z), axis="Y", sides=32, round=0.006, steps=1)
    m.lathe("BrushedSteel", [(r - 0.02, 0.0), (r - 0.02, 0.016), (r - 0.034, 0.02)], at=(x, back + 0.004, z), axis="-Y", sides=32)
    # Pale stripe with minus signs between the two clamps.
    with m.at((x, -0.3925, z), rot=(0, 34, 0)):
        m.prism(WHITE, sector(r - 0.02, r + 0.005, 70, 110, 6), 0.232, rot=BACK, bevel=0.003)
        for part in (-0.07, 0.0, 0.07):
            m.box(BLUE, (0.05, 0.018, 0.016), at=(0, part, r + 0.004), bevel=0.0)
    # Three scored vents in the bare end.
    for k in range(3):
        a = math.radians(90 + 120 * k)
        m.box("Gunmetal", (0.084, 0.016, 0.019), at=(x + 0.047 * math.cos(a), back - 0.0125, z + 0.047 * math.sin(a)),
              rot=(0, -math.degrees(a), 0), bevel=0.003, steps=1)
    m.lathe(BLACK, [(r - 0.012, 0), (r - 0.012, 0.012)], at=(x, front - 0.004, z), axis="Y", sides=28)


def hose_clamp(m, at, r):
    """A worm-drive clamp, the part that holds everything in a garage."""
    with m.at(at, axis="Y"):
        band = [(r - 0.004, -0.028), (r + 0.01, -0.028), (r + 0.01, 0.028), (r - 0.004, 0.028), (r - 0.004, -0.028)]
        m.lathe("ZincAlloy", band, sides=32)
    x, y, z = at
    m.box("ZincAlloy", (0.075, 0.07, 0.035), at=(x, y, z + r + 0.02), bevel=0.008, steps=1)
    m.bolt("BrushedSteel", (x + 0.037, y, z + r + 0.024), "X", 0.024, 0.03)


def cables(m, side):
    """From the screws of a can to the pivot of the gun: the only place that stays put when it tilts."""
    x, z, _r, _back, front = CELL
    slot = RED if side > 0 else BLACK
    m.bolt("BrushedSteel", (side * (x + 0.055), front, z - 0.045), "Y", 0.03, 0.035)
    wparts.cable_lug(m, (side * (x - 0.01), front, z + 0.055), "Y", 0.042)
    end = (side * 0.262, 0.0, AXIS)
    path = wlib.smooth_path([(side * (x - 0.01), front + 0.03, z + 0.055), (side * (x + 0.03), front + 0.14, z + 0.09),
                             (side * (x + 0.02), 0.1, AXIS + 0.04), (side * (x - 0.03), 0.04, AXIS + 0.02), end], 6)
    m.sweep(slot, path, 0.036, sides=10)
    m.lathe("Copper", [(0.075, 0), (0.075, 0.03), (0.05, 0.055), (0.045, 0.085)], at=(side * 0.245, 0, AXIS),
            axis="X" if side > 0 else "-X", sides=20, round=0.006, steps=1)


def warning(m):
    """A yellow triangle with a bolt of lightning on the rear bar."""
    with m.at((0, -0.73, 0.10), rot=(-14, 0, 0)):
        with m.at(rot=BACK):
            triangle = [(-0.235, 0.0), (0.235, 0.0), (0.0, 0.40)]
            m.prism(BLACK, rounded(triangle, 0.055, 3), 0.024, bevel=0.007)
            m.prism(YELLOW, rounded(wlib.inset(triangle, 0.032), 0.035, 3), 0.024, at=(0, 0, 0.007), bevel=0.004)
            bolt = [(0.03, 0.262), (-0.066, 0.125), (-0.008, 0.125), (-0.036, 0.034), (0.068, 0.166), (0.012, 0.166)]
            m.prism(BLACK, bolt, 0.02, at=(0, 0, 0.019))


def cradle(m):
    """The fork that tilts: a trough under the breech with the pins on both sides."""
    m.both_sides(lambda: (wparts.trunnion(m, 0.15, 0.245, radius=0.05, nut="ZincAlloy"),
                          m.box(TEAL, (0.032, 0.36, 0.2), at=(0.176, 0.02, AXIS - 0.03), bevel=0.012, steps=1)))
    m.box(TEAL, (0.38, 0.36, 0.035), at=(0, 0.02, AXIS - 0.142), bevel=0.012, steps=1)


def gun(m):
    """Everything that jumps back: breech box, reels, rails."""
    with m.at((0, 0, AXIS)):
        m.box(TEAL, (0.31, 0.46, 0.27), at=(0, -0.045, 0.02), bevel=0.035, steps=2)
        m.box(BLACK, (0.255, 0.03, 0.2), at=(0, -0.272, 0.024), bevel=0.01, steps=1)
        m.text(WHITE, "ZAP", 0.115, 0.014, at=(0, -0.29, 0.066), rot=BACK)
        m.box("InteriorDark", (0.24, 0.012, 0.075), at=(0, -0.286, -0.024), bevel=0.0)
        knife_switch(m)
        for k in range(STAGES):
            reel(m, k)
        m.lathe(TEAL, [(0.15, FIRST - 0.09), (0.19, FIRST - 0.05), (0.19, FIRST - 0.012)], axis="Y", sides=32, round=0.01)
        end = FIRST + STAGES * PITCH
        m.lathe(TEAL, [(0.168, end - 0.006), (0.168, end + 0.035), (0.150, end + 0.05)], axis="Y", sides=32, round=0.006, steps=1)
        m.rod("InteriorDark", 0.07, (0, end, 0), (0, end + 0.056, 0), sides=16)
        m.both_sides(lambda: rail(m, end))
        jumpers(m)


def reel(m, k):
    """A thread reel full of copper wire. The glowing ring behind it is a node of its own."""
    y, r = FIRST + k * PITCH + 0.045, reel_radius(k)
    for at in (y, y + 0.1):
        m.lathe(WOOD, [(r - 0.004, at), (r, at + 0.006), (r, at + 0.014), (r - 0.004, at + 0.02)], axis="Y", sides=32)
    m.winding("Copper", r - 0.028, 0.013, 4, (0, y + 0.0205 + 0.0395, 0), axis="Y", sides=24)


def rail(m, end):
    """One steel rail of the fork at the muzzle, with a brass ball for the sparks to jump from."""
    side = [(end - 0.1, -0.075), (TIP - HOT, -0.075), (TIP - HOT, 0.075), (end - 0.1, 0.075)]
    m.prism("BrushedSteel", side, 0.045, at=(0.105, 0, 0), rot=SIDE, bevel=0.008)
    m.box("Copper", (0.02, 0.2, 0.07), at=(0.078, TIP - 0.12, 0), bevel=0.006, steps=1)
    for y in (end + 0.09, TIP - 0.09):
        m.bolt("Brass", (0.1275, y, 0), "X", 0.03, 0.022)
    m.rod("Brass", 0.018, (0.105, TIP - 0.085, 0.06), (0.105, TIP - 0.085, 0.115), sides=10)
    m.ball("Brass", 0.036, at=(0.105, TIP - 0.085, 0.13), sides=14)


def hot_rails(m):
    """The ends of the rails, where the sparks burn: blue from old shots, glowing after a few quick ones."""
    tip = rounded([(TIP - HOT, -0.075), (TIP - 0.07, -0.075), (TIP, -0.03), (TIP, 0.045), (TIP - 0.05, 0.075), (TIP - HOT, 0.075)], 0.012, 1)
    with m.at((0, 0, AXIS)):
        m.both_sides(lambda: m.prism("HotMetal", tip, 0.047, at=(0.105, 0, 0), rot=SIDE, bevel=0.008))


def jumpers(m):
    """Short wires hop from reel to reel, as somebody soldered them in a hurry."""
    for k in range(STAGES - 1):
        slot = (RED, YELLOW, BLUE)[k % 3]
        y, r = FIRST + k * PITCH + 0.135, reel_radius(k) - 0.012
        angle = 22 if k % 2 else -22
        with m.at(rot=(0, angle, 0)):
            path = wlib.smooth_path([(0, y, r - 0.02), (0, y + 0.012, r + 0.035), (0, y + 0.0525, r + 0.055),
                                     (0, y + 0.093, r + 0.03), (0, y + 0.105, r - 0.03)], 3)
            m.sweep(slot, path, 0.0155, sides=7)


def knife_switch(m):
    """The big switch on top: two clips, a copper blade, a red handle."""
    base = 0.155
    m.box(WHITE, (0.13, 0.3, 0.03), at=(0, -0.05, base + 0.012), bevel=0.01, steps=1)
    for x in (-0.018, 0.018):
        m.box("Brass", (0.012, 0.045, 0.075), at=(x * 1.35, 0.055, base + 0.055), bevel=0.003, steps=1)
        m.box("Brass", (0.012, 0.045, 0.075), at=(x * 1.35, -0.14, base + 0.055), bevel=0.003, steps=1)
    with m.at((0, 0.055, base + 0.065), rot=(-24, 0, 0)):
        # At the coarsest level the blade must be thick enough to stay, or the handle hangs in the air.
        thick = 0.034 + 0.7 * m.error
        m.box("Copper", (thick, 0.25, thick), at=(0, -0.115, 0), bevel=0.004, steps=1)
        m.lathe(RED, [(0.024, 0.22), (0.033, 0.235), (0.030, 0.30), (0.036, 0.345), (0.024, 0.37)], axis="-Y", sides=16,
                round=0.008, steps=1)


def glow(k):
    """Ring before reel `k` and lamp number `k` on the back of the breech: both show the charge."""
    def make(m):
        with m.at((0, 0, AXIS)):
            r, y = reel_radius(k) - 0.012, FIRST + k * PITCH
            m.lathe("EnergyGlow", [(r - 0.006, y - 0.012), (r, y), (r, y + 0.037), (r - 0.006, y + 0.049)], axis="Y", sides=30)
            # Far away the six lamps grow together into one bar, large enough not to be left out.
            wide, high = max(0.031, 0.93 * m.error), max(0.06, 2.5 * m.error)
            m.box("EnergyGlow", (wide, max(0.016, 1.15 * m.error), high), at=(-0.0975 + 0.039 * k, -0.291, -0.024), bevel=0.004, steps=1)
    return make


wrig.node("Ring", wparts.ring, rig.base)
wrig.node("Carriage", carriage, rig.yaw)
wrig.node("Cradle", cradle, rig.pitch)
wrig.node("Gun", gun, rig.recoil)
wrig.node("Hot_Rails", hot_rails, rig.recoil)
for number in range(STAGES):
    wrig.node(f"Glow_{number}", glow(number), rig.recoil)
wrig.report("rail_zapper", limits=(1.7, 1.5, 3.0), recoil=TRAVEL)
wrig.export("rail_zapper")
wview.pictures("rail_zapper")
