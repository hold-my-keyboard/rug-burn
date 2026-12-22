# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Slabside: frame, gap between cab and box, stack and snorkel, tool boxes, tail."""

import math

import bigrig_chassis as C
import bigrig_gear as G
import bigrig_kit as K
import bigrig_skin as S
import sb_layout as L
from bigrig_kit import Bag, frame, lerp, wall
from mathutils import Matrix, Vector

YELLOW = "ColorPlastic#f0b414"
RAIL_FACE = L.RAIL_X + 0.1
STACK = Vector((1.55, 0.98, 1.98))
BAR_Y = L.BOX_Y0 - 0.04
FLAP_Y = -4.38
BOX_X = 1.32            # tool boxes: middle


def rails():
    bag = C.ladder_frame(L.RAIL_X, L.RAIL_Z0, L.RAIL_Z1, L.FRAME_Y0, L.FRAME_Y1, [-4.2, -2.7, -0.9, 0.9, 1.7], [-4.3, -3.95, -3.05, -2.4, -1.35, -0.6, 0.3])
    outline = K.fillet([(-0.78, -1.05), (0.78, -1.05), (0.78, 2.05), (0.66, 2.3), (0.66, 4.05), (-0.66, 4.05), (-0.66, 2.3), (-0.78, 2.05)], 0.1, 2)
    C.base_plate(bag, outline, 1.27, [("RUG BURN", 0.4, 0.25), ("SLABSIDE  1:64", -0.4, 0.25)], 0.12, [(0, 2.62), (0, -0.88)], (0.0, 2.22))
    C.gearbox(bag, 1.0, 2.0, 1.27, 0.34)
    # bearers between frame and box
    for sx in (-1, 1):
        bag.box("BlackPlastic", (sx * L.RAIL_X, -1.9, 1.7), (0.22, 5.1, 0.14), 0.0)
    for y in (-4.2, -2.7, -0.7, 0.4):
        bag.box("BlackPlastic", (0, y, 1.71), (3.1, 0.1, 0.12), 0.01)
    # floor of the box, seen from below and through the arches
    bag.box("BlackPlastic", (0, -1.85, 2.05), (1.6, 4.9, 0.06), 0.0)
    bag.box("BlackPlastic", (0, 0.0, 1.8), (3.12, 1.3, 0.06), 0.0)
    return bag


def gap():
    """Between cab and box: bellows, air lines, snorkel, jerrycans, foot of the stack."""
    bag = Bag()
    y0, y1 = L.BOX_Y1, L.CAB_Y0
    # floor plate over the frame
    bag.box("ZincAlloy", (0, (y0 + y1) / 2, 1.78), (2.9, 0.62, 0.06), 0.012)
    bag.tread("ZincAlloy", Matrix.Translation((0, (y0 + y1) / 2, 1.808)), 2.7, 0.4, 0.17, 0.014)
    # rubber bellows between cab and box
    for k in range(5):
        y = lerp(y0 + 0.03, y1 - 0.06, k / 4)
        bag.prism("TireRubber", K.rrect(1.5, 1.3, 0.12, 3), Matrix(((1, 0, 0, 0), (0, 0, 1, y), (0, 1, 0, 2.75), (0, 0, 0, 1))), 0.1, 0.04)
    for x, color in ((-1.0, C.RED), (-0.86, C.BLUE)):
        C.curly_line(bag, color, (x, y1 - 0.12, 3.1), (x, y1 - 0.2, 1.83), turns=7)
        bag.box("ZincAlloy", (x, y1 - 0.05, 3.12), (0.1, 0.12, 0.1), 0.012)
    # snorkel on the left
    x, y = -1.5, 0.98
    bag.tube("BlackPlastic", [(x, y, 1.8), (x, y, 4.35)], 0.12, 16)
    bag.prism("BlackPlastic", K.rrect(0.36, 0.34, 0.07), Matrix.Translation((x, y, 4.32)), 0.34, 0.03)
    for k in range(5):
        bag.box("InteriorDark", (x, y + 0.168, 4.4 + 0.05 * k), (0.27, 0.012, 0.024), 0.0)
        bag.box("InteriorDark", (x - 0.178, y, 4.4 + 0.05 * k), (0.012, 0.25, 0.024), 0.0)
    for z in (2.3, 3.6):
        bag.lathe("ZincAlloy", [(0.115, z - 0.03), (0.135, z - 0.03), (0.135, z + 0.03), (0.115, z + 0.03)], (x, y, 0), sides=16, loop=True)
        bag.box("ZincAlloy", (x + 0.14, y - 0.13, z), (0.12, 0.24, 0.05), 0.01)
    # foot of the stack: out of the frame, along the gap, up
    s = STACK
    bag.tube("BrushedSteel", [(0.55, s.y, 1.5), (0.95, s.y, 1.5), (0.95, s.y, 1.92), (s.x, s.y, 1.92), (s.x, s.y, 2.05)], 0.09, 12, corner=0.12, k=4)
    for z in (2.35, 3.4):
        bag.box("ZincAlloy", (s.x - 0.16, s.y - 0.14, z), (0.1, 0.26, 0.06), 0.01)
    return bag


def side_part():
    """Part_SideRight: a long tool box, a rack with two cans, and the striped side guard."""
    bag = Bag()
    x = BOX_X
    # tool box
    y0, y1 = -0.98, 0.42
    yc, w = (y0 + y1) / 2, y1 - y0
    bag.box("BodyPaint", (x, yc, 1.2), (0.8, w, 0.62), 0.04)
    bag.box("ZincAlloy", (x, yc, 1.52), (0.86, w + 0.05, 0.07), 0.02)
    bag.prism("BodyPaint", K.rrect(w - 0.16, 0.46, 0.05), wall((x + 0.395, yc, 1.2), (1, 0, 0)), 0.03, 0.01)
    for y in (yc - 0.42, yc + 0.42):
        G.tee_latch(bag, (x + 0.424, y, 1.28), Vector((1, 0, 0)))
        G.hinge(bag, Vector((x + 0.424, y, 1.0)), Vector((1, 0, 0)), 0.14, across=True)
    for y in (y0 + 0.06, y1 - 0.06):
        bag.rivet_row("ZincAlloy", (x + 0.4, y, 0.98), (x + 0.4, y, 1.42), (1, 0, 0), 0.14, 0.028, 0.02)
    # two cans in a rack
    a0, a1 = 0.52, 1.16
    bag.box("BlackPlastic", (x, (a0 + a1) / 2, 0.92), (0.74, a1 - a0, 0.06), 0.012)
    for k in range(2):
        y = lerp(a0, a1, (k + 0.5) / 2)
        can(bag, (x, y, 0.95), 0.27)
    for z in (1.12, 1.36):
        bag.sweep("BlackPlastic", [(-0.025, -0.01), (0.025, -0.01), (0.025, 0.014), (-0.025, 0.014)], K.fillet([(x - 0.3, a0 - 0.02, z), (x + 0.34, a0 - 0.02, z), (x + 0.34, a1 + 0.02, z), (x - 0.3, a1 + 0.02, z)], 0.05, 2, closed=False), [(0, -1, 0)] + [(1, -1, 0)] * 3 + [(1, 1, 0)] * 3 + [(0, 1, 0)])
    # side guard: two bars, the lower one with warning stripes
    gx = x + 0.4
    for y in (-0.8, 0.1, 1.0):
        bag.box("BlackPlastic", (gx - 0.06, y, 0.78), (0.07, 0.07, 0.5), 0.012)
    bag.box("BlackPlastic", (gx, 0.09, 0.62), (0.06, 2.2, 0.17), 0.016)
    face = S.Skin([[(gx + 0.03, y, z) for z in (0.54, 0.7)] for y in (-1.1, 1.3)], closed=False, inside=(0, 0, 0.6))
    G.hazard(bag, face, -0.94, 1.12, 0.62, 0.06, (-1, 0, 0), YELLOW)
    return bag


def can(bag, foot, w):
    """A fuel can: pressed cross on its side, three-bar handle, cap."""
    x, y, z = foot
    h, d = 0.56, 0.62
    outline = K.fillet([(-d / 2, 0), (d / 2, 0), (d / 2, h - 0.1), (d / 2 - 0.12, h), (-d / 2, h)], [0.05, 0.05, 0.05, 0.05, 0.07], 3)
    m = Matrix(((1, 0, 0, x), (0, 0, 1, y - w / 2), (0, 1, 0, z), (0, 0, 0, 1)))
    bag.prism("TrimPaint", outline, m, w, 0.035)
    for sy in (-1, 1):
        for turn in (-40, 40):
            bag.box("TrimPaint", (x - 0.02, y + sy * w / 2, z + 0.25), (0.46, 0.024, 0.045), 0.008, rot=(0, turn, 0))
    for q in (-0.07, 0.0, 0.07):
        bag.tube("TrimPaint", [(x - 0.2, y + q, z + h - 0.03), (x - 0.2, y + q, z + h + 0.07), (x + 0.1, y + q, z + h + 0.07), (x + 0.1, y + q, z + h - 0.03)], 0.02, 6, corner=0.04, k=2)
    bag.lathe("ZincAlloy", [(0.055, 0.0), (0.055, 0.07), (0.04, 0.085), (0, 0.085)], (x + 0.235, y, z + h - 0.07), (0.6, 0, 1), 12)


def side_mounts():
    """What stays when the boxes are gone: brackets, an air tank, battery with its leads."""
    right = Bag()
    x = RAIL_FACE
    for y in (-0.8, -0.1, 0.36, 1.05):
        right.box("BlackPlastic", (x + 0.05, y, 1.3), (0.08, 0.1, 0.72), 0.012)
        right.box("BlackPlastic", (x + 0.3, y, 0.97), (0.52, 0.09, 0.07), 0.012)
        for z in (1.42, 1.56):
            right.bolt("ZincAlloy", (x + 0.09, y, z), (1, 0, 0), 0.03, 0.03, washer=False)
    C.drum(right, "TrimPaint", (0.98, -0.66, 1.3), (0.98, 0.24, 1.3), 0.17, 0.05, 20)
    for y in (-0.45, 0.02):
        C.strap(right, "ZincAlloy", (0.98, y, 1.3), (0, 1, 0), 0.17, 0.05, (1, 0, 0.4), 0.014)
    right.box("BlackPlastic", (1.02, 0.72, 1.22), (0.42, 0.44, 0.42), 0.02)
    right.box("ColorPlastic#5d6b3a", (1.02, 0.72, 1.45), (0.44, 0.46, 0.06), 0.012)
    for y, color in ((0.6, C.RED), (0.84, "BlackPlastic")):
        right.lathe("ZincAlloy", [(0.035, 0), (0.035, 0.05), (0, 0.05)], (1.12, y, 1.47), sides=10)
        right.tube(color, [(1.12, y, 1.5), (0.95, y, 1.58), (0.74, y, 1.58)], 0.018, 6, corner=0.04)
    return Bag().both(right)


def tail():
    """Lamps, hitch and mud flaps under the rear edge of the box."""
    bag, right = Bag(), Bag()
    back = (0, -1, 0)
    zl = L.TAILLIGHTS[1].z
    bag.box("BlackPlastic", (0, BAR_Y, zl), (3.3, 0.1, 0.34), 0.03)
    for x in (0.98, 1.3):
        C.round_lamp(right, (x, BAR_Y - 0.045, zl), back, 0.12, "TaillightLens", "ZincAlloy")
    C.round_lamp(right, (1.54, BAR_Y - 0.045, zl), back, 0.07, "SignalLens", "ZincAlloy")
    for z in (-0.1, 0.1):
        right.bolt("ZincAlloy", (0.72, BAR_Y - 0.04, zl + z), back, 0.03, 0.03, washer=False)
    m = L.REAR_MOUNT
    C.pintle(bag, BAR_Y - 0.03, m)
    x, w = 1.32, 0.94
    right.box("BlackPlastic", (x - 0.1, FLAP_Y, 1.5), (1.2, 0.07, 0.07), 0.012)
    right.box("TireRubber", (x, FLAP_Y - 0.03, 0.9), (w, 0.045, 1.14), 0.012)
    right.box("ZincAlloy", (x, FLAP_Y - 0.06, 0.42), (w - 0.06, 0.03, 0.12), 0.01)
    bag.both(right)
    return bag


def rear_bumper():
    """Part_RearBumper: a striped steel channel with rubber blocks."""
    bag = Bag()
    y, z = BAR_Y - 0.11, 0.86
    back = (0, -1, 0)
    prof = [(-0.17, 0.12), (-0.17, -0.05), (-0.13, -0.08), (0.13, -0.08), (0.17, -0.05), (0.17, 0.12), (0.13, 0.12), (0.13, -0.03), (-0.13, -0.03), (-0.13, 0.12)]
    bag.loft("BlackPlastic", [[(x, y + d, z + u) for u, d in prof] for x in (-1.72, 1.72)])
    face = S.Skin([[(x, y - 0.08, q) for q in (z - 0.13, z + 0.13)] for x in (-1.72, 1.72)], closed=False, inside=(0, 0, z))
    for x0, x1 in ((-1.4, -0.42), (0.42, 1.4)):
        G.hazard(bag, face, x0, x1, z, 0.1, (0, 1, 0), YELLOW)
    for sx in (-1, 1):
        bag.box("TireRubber", (sx * 1.56, y - 0.07, z), (0.2, 0.1, 0.3), 0.03)
        bag.box("BlackPlastic", (sx * 0.6, y + 0.09, 1.08), (0.12, 0.12, 0.56), 0.016)
        bag.box("ZincAlloy", (sx * 0.6, y + 0.03, 1.28), (0.24, 0.05, 0.2), 0.012)
    bag.prism("ColorPlastic#e9e4d2", K.rrect(0.6, 0.2, 0.03), wall((0, y - 0.075, z), back), 0.025, 0.006)
    bag.text("BlackPlastic", "RB 2-64", wall((0, y - 0.1, z), back), 0.16, 0.02, 1.05)
    return bag
