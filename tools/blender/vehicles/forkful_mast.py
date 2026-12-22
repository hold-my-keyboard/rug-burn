# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Forkful: the telescopic mast. Outer rails belong to the body, the inner stage rises half as far as the forks."""

import numpy as np

from loader_kit import *

Y = 1.82  # middle of the mast
RAIL_X, RAIL_W, RAIL_D = 0.81, 0.21, 0.40
FOOT, HEAD = 0.36, 3.42
STAGE_X = 0.62
CHAIN_X = 0.36
RAM_Y = Y - 0.285
BACK = Y - 0.23  # plane of the beams that tie the outer rails together
TRAVEL = 1.5  # how far the forks rise; the inner stage rises half of it
CARRIAGE = Y + 0.30


def channel(x, side, width, depth, wall=0.055):
    """A C-profile that opens towards the middle of the mast."""
    a, b = side * width / 2, depth / 2
    w = side * wall
    return outline([(x + a, Y - b, 0.03), (x + a, Y + b, 0.03), (x - a, Y + b, 0.015), (x - a, Y + b - wall, 0.012), (x + a - w, Y + b - wall, 0.03), (x + a - w, Y - b + wall, 0.03), (x - a, Y - b + wall, 0.012), (x - a, Y - b, 0.015)])


def outer():
    """Rails, cross members, lift and tilt cylinders: everything that stays with the body."""
    out = Group()
    for s in (-1, 1):
        x = s * RAIL_X
        out += slab(channel(x, s, RAIL_W, RAIL_D), FOOT, HEAD, r=0.012).paint("Gunmetal")
        # Ground running face on the inside of each rail.
        for y in (Y - RAIL_D / 2 + 0.058, Y + RAIL_D / 2 - 0.058):
            out += box((0.10, 0.012, HEAD - FOOT - 0.1), (x - s * 0.03, y, (HEAD + FOOT) / 2), 0.003).paint("BrushedSteel")
        face = s * (RAIL_X + RAIL_W / 2)
        out += stripes(0.30, 0.40, 0.16, 0.7, r=0.03).face((s, 0, 0), (face + s * 0.018, Y, HEAD - 0.30), (0, 0, 1))
        out += load_plate(s).face((s, 0, 0), (face + s * 0.012, Y, 2.56), (0, 0, 1))
        out += along(bolt(0.042, 0.035), [(face, Y + d, z) for d in (-0.11, 0.11) for z in (2.30, 2.02)], (s, 0, 0))
        out += ram(s)
        out += tilt_ram(s)
        # Guide rollers at the head of the rail.
        out += cylinder(0.075, 0.05, (s * 0.725, Y + 0.02, HEAD - 0.13), "X", 0.015).paint("Chrome")
        # The free end of the chain drops into a guide; the lower beam of the stage passes in front of it.
        out += box((0.14, 0.11, 1.06), (s * CHAIN_X, Y - 0.12, 0.98), 0.03).paint("BlackPlastic")
        out += slab(rrect(0.168, 0.13, 0.03, s * CHAIN_X, Y - 0.125), 1.49, 1.545, r=0.005, holes=[rrect(0.12, 0.09, 0.015, s * CHAIN_X, Y - 0.12)]).paint("ZincAlloy")
    for z, h in ((0.56, 0.34), (1.86, 0.20), (3.18, 0.20)):
        out += slab(rrect(1.62, h, 0.04, 0, z), BACK - 0.045, BACK + 0.045, "XZ", r=0.014).paint("Gunmetal")
        out += both(along(bolt(0.036, 0.03), [(0.79, BACK - 0.045, z + d) for d in (-h * 0.28, h * 0.28)], (0, -1, 0)))
    # Pressure lines from the valve block to the cylinders.
    for s in (-1, 1):
        out += hose([(s * 0.30, 1.43, 1.52), (s * 0.30, 1.53, 1.52, 0.08), (s * 0.44, 1.53, 1.0, 0.2), (s * 0.44, 1.50, 0.62, 0.1), (s * 0.54, RAM_Y, 0.62)], 0.034, 0.1)
    return out


def load_plate(s):
    """The rating plate every fork lift carries."""
    out = group(slab(rrect(0.27, 0.19, 0.02), -0.02, 0.006, r=0.004, r_lo=0.0).paint("ColorPlastic", "#f1ead6"))
    if Q.fine():
        out += text("MAX", 0.045, 0.012, "NotoSans-Bold").paint("ColorPlastic", "#16171a").move(-0.055, 0.045, 0.0)
        out += text("64 g", 0.07, 0.012, "NotoSans-Bold").paint("ColorPlastic", "#c8281e").move(0.0, -0.035, 0.0)
        out += box((0.09, 0.012, 0.01), (0.07, 0.045, 0.006)).paint("ColorPlastic", "#16171a")
    return out


def ram(s):
    """Barrel of a lift cylinder with its clamps and gland; the rod belongs to the stage."""
    x = s * STAGE_X
    out = group(lathe([(0, 0.44), (0.09, 0.44, 0.02), (0.09, 0.56, 0.01), (0.078, 0.57), (0.078, 2.28), (0.092, 2.29), (0.092, 2.40, 0.015), (0.05, 2.42)] + [(0.0, 2.42)], (x, RAM_Y, 0)).paint("TrimPaint"))
    for z in (0.72, 1.86):
        out += box((0.23, 0.13, 0.09), (x, RAM_Y + 0.01, z), 0.03).paint("Gunmetal")
        out += both_sides(bolt(0.024, 0.024).face((0, -1, 0), (0.09, RAM_Y - 0.055, z)), x)
    # The rod slides through a bush in the upper beam.
    out += lathe([(0.048, 3.06), (0.085, 3.06, 0.01), (0.085, 3.285, 0.01), (0.048, 3.285)], (x, RAM_Y, 0), ring=True).paint("ZincAlloy")
    return out


def both_sides(part, x):
    """A part left and right of the line x."""
    return group(part.move(x), part.mirror().move(x))


def tilt_ram(s):
    """Tilt cylinder from a clamp on the front post to the back of the rail."""
    a, b = np.array([s * 0.963, 1.037, 2.38]), np.array([s * 0.86, 1.60, 2.74])
    d = unit(b - a)
    out = group(rod(a + d * 0.08, a + d * 0.42, 0.058, 0.012).paint("TrimPaint"), rod(a + d * 0.42, b, 0.028).paint("Chrome"))
    out += cylinder(0.066, 0.05, a + d * 0.40, d, 0.012).paint("BrushedSteel")
    out += box((0.17, 0.19, 0.13), a - d * 0.01, 0.04).paint("Gunmetal")
    out += cylinder(0.05, 0.12, b, "X", 0.01).paint("BrushedSteel")
    out += box((0.14, 0.06, 0.18), b + np.array([0, 0.04, 0]), 0.015).paint("Gunmetal")
    return out


def stage():
    """The inner rails with the head carrying the chain wheels; chrome rods slide out of the cylinders."""
    out = Group()
    top = HEAD - 0.02
    for s in (-1, 1):
        out += slab(channel(s * STAGE_X, s, 0.15, 0.30, 0.045), 0.44, top - 0.06, r=0.01).paint("BrushedSteel")
        out += cylinder(0.042, 2.72, (s * STAGE_X, RAM_Y, 1.96), r=0.01).paint("Chrome")
        # Yoke that ties the rod to the head.
        out += box((0.144, 0.42, 0.09), (s * STAGE_X, Y - 0.17, top - 0.06), 0.02).paint("ZincAlloy")
        out += cylinder(0.055, 0.05, (s * STAGE_X, RAM_Y, top + 0.01), r=0.01, sides=6).paint("BrushedSteel")
        out += chain(s * CHAIN_X, top - 0.02)
    out += box((1.38, 0.10, 0.20), (0, Y - 0.10, top - 0.07), 0.025).paint("ZincAlloy")
    out += box((1.38, 0.10, 0.11), (0, Y, 0.42), 0.025).paint("ZincAlloy")
    # Hoses for the side shift ride with the stage.
    for d in (-0.05, 0.05):
        out += tube(path([(d, Y - 0.02, 0.45), (d, Y - 0.10, 0.62, 0.05), (d, Y - 0.10, top + 0.04, 0.10), (d, Y + 0.10, top + 0.04, 0.10), (d, Y + 0.10, 1.12)]), 0.026).paint("TireRubber")
    out += cylinder(0.075, 0.16, (0, Y, top - 0.045), "X", 0.015).paint("BlackPlastic")
    return out


def chain(x, z):
    """Leaf chain from the carriage over its wheel and down to the anchor behind the mast."""
    r = 0.115
    y = Y + 0.005
    run = [(x, y + r, 1.16), *[(x, b, a) for b, a in arc(y, z, r, 0, 180, 7)], (x, y - r - 0.01, 0.74)]
    out = leaf_chain(run, 0.135, leaves=3, thick=0.03, width=0.085)
    out += lathe([(0, -0.055), (r - 0.036, -0.055, 0.01), (r - 0.036, 0.055, 0.01), (0, 0.055)], (x, y, z), "X").paint("Gunmetal")
    for h in (-0.062, 0.062):
        out += cylinder(r + 0.012, 0.016, (x + h, y, z), "X").paint("ZincAlloy")
    out += cylinder(0.035, 0.22, (x, y, z), "X", 0.01).paint("BrushedSteel")
    out += both_sides(box((0.03, 0.12, 0.22), (0.095, y - 0.02, z - 0.06), 0.008), x).paint("ZincAlloy")
    return out


def carriage():
    """The frame that rides in the inner rails, with the load guard."""
    y = CARRIAGE
    out = Group()
    # Finger bars; the upper one has the notches in which the forks lock.
    notched = [(-0.87, 1.10), (0.87, 1.10), (0.87, 1.30)]
    for k in range(9):
        x = 0.68 - k * 0.17
        notched += [(x + 0.02, 1.30), (x + 0.02, 1.272), (x - 0.02, 1.272), (x - 0.02, 1.30)]
    out += slab(outline(notched + [(-0.87, 1.30)]), y - 0.05, y + 0.05, "XZ", r=0.0, r_lo=0.0).paint("ZincAlloy")
    out += slab(rrect(1.74, 0.20, 0.03, 0, 0.52), y - 0.05, y + 0.05, "XZ", r=0.012).paint("ZincAlloy")
    for s in (-1, 1):
        out += box((0.09, 0.11, 0.86), (s * 0.80, y, 0.86), 0.02).paint("ZincAlloy")
        out += box((0.07, 0.42, 0.74), (s * 0.485, y - 0.20, 0.86), 0.02).paint("ZincAlloy")
        for z in (0.60, 1.12):
            out += cylinder(0.082, 0.075, (s * 0.56, Y, z), "X", 0.015).paint("Chrome")
        out += along(bolt(0.036, 0.03), [(s * 0.80, y + 0.055, z) for z in (0.66, 0.86, 1.06)], (0, 1, 0))
        # Chain anchor: threaded rod with lock nuts.
        out += box((0.16, 0.20, 0.07), (s * CHAIN_X, y - 0.12, 1.12), 0.015).paint("ZincAlloy")
        out += rod((s * CHAIN_X, Y + 0.12, 1.0), (s * CHAIN_X, Y + 0.12, 1.20), 0.022).paint("BrushedSteel")
        for z in (1.055, 1.18):
            out += cylinder(0.042, 0.035, (s * CHAIN_X, Y + 0.12, z), sides=6).paint("Brass")
    # Side shift cylinder between the bars.
    out += cylinder(0.055, 0.62, (-0.16, y, 0.86), "X", 0.012).paint("TrimPaint")
    out += cylinder(0.028, 1.50, (0, y, 0.86), "X").paint("Chrome")
    out += cylinder(0.066, 0.05, (0.13, y, 0.86), "X", 0.012).paint("BrushedSteel")
    out += load_guard(y)
    return out


def load_guard(y):
    """The rack that keeps the load off the driver."""
    out = group(tube(path([(-0.84, y, 1.22), (-0.84, y, 2.30, 0.13), (0.84, y, 2.30, 0.13), (0.84, y, 1.22)]), 0.046).paint("BlackPlastic"))
    out += rod((-0.84, y, 1.78), (0.84, y, 1.78), 0.03).paint("BlackPlastic")
    for k in range(5):
        x = (k - 2) * 0.28
        out += rod((x, y, 1.26), (x, y, 2.28), 0.028).paint("BlackPlastic")
    for s in (-1, 1):
        out += box((0.13, 0.13, 0.14), (s * 0.84, y, 1.30), 0.02).paint("BlackPlastic")
        out += bolt(0.032, 0.028).face((0, 1, 0), (s * 0.84, y + 0.065, 1.30))
    return out


def forks():
    """Both forks; the game hides them when a plow sits in front."""
    return group(fork(-0.50), fork(0.50))


def fork(x):
    """An L-shaped fork: hooked over the carriage, heel with a radius, blade tapering to a painted tip."""
    back = CARRIAGE + 0.055
    side = outline([
        (back, 1.36, 0.02), (back, 0.26, 0.16), (3.05, 0.26, 0.6), (3.39, 0.285, 0.02), (3.39, 0.325, 0.02),
        (2.9, 0.40, 0.8), (back + 0.135, 0.40, 0.07), (back + 0.115, 1.36, 0.02),
    ])
    out = group(slab(side, x - 0.15, x + 0.15, "YZ", r=0.022).paint("BrushedSteel"))
    hook = outline([(back - 0.15, 1.24, 0.01), (back - 0.115, 1.24, 0.01), (back - 0.115, 1.315, 0.01), (back + 0.05, 1.315, 0.01), (back + 0.05, 1.375, 0.03), (back - 0.15, 1.375, 0.03)])
    out += slab(hook, x - 0.12, x + 0.12, "YZ", r=0.012).paint("Gunmetal")
    low = outline([(back - 0.15, 0.395, 0.01), (back + 0.03, 0.395, 0.01), (back + 0.03, 0.43, 0.01), (back - 0.115, 0.43, 0.01), (back - 0.115, 0.47, 0.01), (back - 0.15, 0.47, 0.01)])
    out += slab(low, x - 0.12, x + 0.12, "YZ", r=0.008).paint("Gunmetal")
    # Locking pin with a pull ring, and a painted sleeve on the tip.
    out += cylinder(0.034, 0.13, (x, back - 0.01, 1.42), r=0.01).paint("Chrome")
    out += ring(0.036, 0.009, (x, back - 0.01, 1.505), "Y").paint("Chrome")
    tip = outline([(3.13, 0.255, 0.01), (3.402, 0.275, 0.022), (3.402, 0.335, 0.022), (3.13, 0.382, 0.01)])
    out += slab(tip, x - 0.156, x + 0.156, "YZ", r=0.022).paint("EnamelMetal", "#f5b800")
    return out
