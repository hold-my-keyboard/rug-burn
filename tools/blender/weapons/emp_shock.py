# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""EMP shock: a coil tower on the nose of the car, copper wire around a glowing core between white insulators.

Mounted at the front: the mounting face is y = 0, everything stands in front of it. The segments `Glow_0`..`Glow_3` of
the core light up from the bottom while it charges, `Head` rises and the two electrodes `Arm_L`, `Arm_R` swing out.
"""

import itemkit as kit
import toymodel as rm
import toyparts as rp
from mathutils import Vector

YELLOW = "#eeb41c"
CERAMIC = "#f4f1e8"
BLACK = "#17181b"
Y = 0.47
FLOOR = -0.17
# The four windows of the core: bottom and top of each winding.
STAGES = [(0.12, 0.29), (0.345, 0.50), (0.555, 0.69), (0.745, 0.86)]
RADII = (0.185, 0.16, 0.138, 0.118)


def insulator(z0, z1, radius, ribs=2, shrink=0.0):
    """White ribbed porcelain."""
    h = (z1 - z0) / ribs
    rows = [(0, z0)]
    for k in range(ribs):
        r = radius - shrink * k
        a = z0 + h * k
        rows += [(r * 0.72, a), (r, a + h * 0.30), (r, a + h * 0.52), (r * 0.72, a + h * 0.96)]
    rows.append((0, z1))
    return rp.lathe(rows, "ColorPlastic", CERAMIC, 30, [0] + [0, h * 0.16, h * 0.16, 0] * ribs + [0], 2, at=(0, Y, 0))


def base():
    parts = kit.front_bracket(0.86, 0.5, -0.06, 0.74, 0.30)
    # Transformer: a yellow case with cooling fins on both sides and a black lid.
    case = rp.rect(0.50, 0.46, 0.05, (0, Y))
    parts.append(rp.slab(case, 0.20, "EnamelMetal", YELLOW, edge=0.018, steps=2, at=(0, 0, FLOOR + 0.02)))
    parts.append(rp.slab(rp.rect(0.56, 0.52, 0.06, (0, Y)), 0.035, "Gunmetal", None, edge=0.012, steps=2, at=(0, 0, FLOOR + 0.135)))
    parts.append(rp.slab(rp.rect(0.56, 0.52, 0.06, (0, Y)), 0.03, "Gunmetal", None, edge=0.01, at=(0, 0, FLOOR - 0.085)))
    for side in (-1, 1):
        for k in range(7):
            parts.append(rp.slab(rp.rect(0.085, 0.155, 0.02), 0.02, "EnamelMetal", YELLOW, edge=0.006, at=(side * 0.275, Y - 0.18 + 0.06 * k, FLOOR + 0.022), z=(0, 1, 0), x=(1, 0, 0)))
        for y in (Y - 0.21, Y + 0.21):
            parts.append(rp.screw((side * 0.235, y, FLOOR + 0.152), (0, 0, 1), 0.024))
    # The sign on the front: a yellow triangle with a bolt on a black plate.
    face = Y + 0.23
    parts.append(rp.on_surface(rp.rect(0.27, 0.15, 0.025), 0.016, "EnamelMetal", BLACK, at=(0, face, FLOOR + 0.022), normal=(0, 1, 0)))
    flash = [(0.045, 0.062), (-0.052, -0.008), (-0.006, -0.008), (-0.045, -0.062), (0.052, 0.012), (0.008, 0.012)]
    parts.append(rp.on_surface(flash, 0.014, "ColorGlow", "#6fe9ff", at=(0, face + 0.01, FLOOR + 0.022), normal=(0, 1, 0)))
    # Porcelain foot, then a copper primary: a flat cone of thick tube.
    parts.append(insulator(FLOOR + 0.145, STAGES[0][0] - 0.02, 0.25, 2, 0.015))
    parts.append(rp.coil(0.31, 0.052, 2.6, 0.02, "Copper", None, (0, Y, FLOOR + 0.20), per_turn=28, sides=8, taper=0.11))
    for k in range(3):
        a = rp.TAU * (k / 3 + 0.08)
        c, s = rp.math.cos(a), rp.math.sin(a)
        parts.append(rp.rod((0.275 * c, Y + 0.275 * s, FLOOR + 0.14), (0.265 * c, Y + 0.265 * s, FLOOR + 0.36), 0.02, "ColorPlastic", CERAMIC, 10, 0.006))
    # Cap plates, windings and porcelain between the windows.
    for n, ((z0, z1), r) in enumerate(zip(STAGES, RADII)):
        turns = (z1 - z0 - 0.034) / 0.036
        parts.append(rp.coil(r - 0.018, 0.036, turns, 0.0125, "Copper", None, (0, Y, z0 + 0.016), per_turn=22, sides=6))
        for z in (z0, z1):
            parts.append(rp.disc(r + 0.012, 0.022, "Brass", None, 30, 0.007, at=(0, Y, z)))
        if n + 1 < len(STAGES):
            parts.append(insulator(z1 + 0.006, STAGES[n + 1][0] - 0.006, r + 0.035, 1))
    # Three rods tie the tower together.
    for k in range(3):
        a = rp.TAU * (k / 3 + 0.25)
        c, s = rp.math.cos(a), rp.math.sin(a)
        parts.append(rp.rod((0.225 * c, Y + 0.225 * s, FLOOR + 0.32), (0.105 * c, Y + 0.105 * s, STAGES[-1][1] + 0.005), 0.0105, "ColorPlastic", BLACK, 8))
    # Fat cables from the case back to the car.
    for x in (-0.13, 0.13):
        parts.append(rp.rod((x, Y - 0.20, FLOOR + 0.03), (x, Y - 0.275, FLOOR + 0.03), 0.042, "Brass", None, 6, 0.006))
        parts.append(rp.hose([(x, Y - 0.26, FLOOR + 0.03), (x, Y - 0.33, FLOOR + 0.05), (x * 1.15, Y - 0.39, FLOOR + 0.17), (x * 1.2, 0.045, FLOOR + 0.23)], 0.03, "ColorPlastic", "#d3221b" if x > 0 else BLACK, 9, 6))
    # A guard hoop, because this stands where cars meet.
    hoop = [(-0.40, 0.03, -0.20), (-0.44, 0.40, -0.215), (-0.36, Y + 0.33, -0.22), (0, Y + 0.385, -0.22), (0.36, Y + 0.33, -0.22), (0.44, 0.40, -0.215), (0.40, 0.03, -0.20)]
    parts.append(rp.hose(hoop, 0.036, "Chrome", None, 12, 8))
    for x in (-0.18, 0.18):
        parts.append(rp.rod((x, Y + 0.2, FLOOR - 0.085), (x, Y + 0.355, -0.22), 0.02, "ZincAlloy", None, 8))
    # Sockets of the two electrodes.
    for side in (-1, 1):
        parts.append(rp.rod((side * 0.24, Y, FLOOR + 0.165), (side * 0.36, Y, FLOOR + 0.19), 0.028, "Gunmetal", None, 10, 0.006))
        parts.append(rp.disc(0.05, 0.075, "Gunmetal", None, 18, 0.01, at=(side * 0.375, Y, FLOOR + 0.195), z=(0, 1, 0)))
    return parts


def head():
    """A chrome doughnut on a porcelain neck with a crown of points."""
    z = STAGES[-1][1]
    top = z + 0.125
    parts = [insulator(z + 0.004, z + 0.075, 0.10, 1)]
    parts.append(rp.rod((0, Y, z - 0.22), (0, Y, z + 0.02), 0.03, "Chrome", None, 12))
    parts.append(rp.ring(0.185, 0.072, "Chrome", None, 40, 16, at=(0, Y, top)))
    parts.append(rp.disc(0.145, 0.05, "Copper", None, 32, 0.012, at=(0, Y, top)))
    parts.append(rp.lathe([(0, 0), (0.07, 0), (0.07, 0.03), (0.035, 0.05), (0.022, 0.085), (0, 0.085)], "Brass", None, 20, [0, 0, 0.01, 0.01, 0.006, 0], at=(0, Y, top + 0.02)))
    parts.append(rp.ball(0.046, "Chrome", None, (0, Y, top + 0.13), 18, 10))
    return parts


def electrode(side):
    """A bent brass horn with a chrome ball, folded against the tower at rest."""
    root = Vector((side * 0.375, Y, FLOOR + 0.195))
    path = [root, root + Vector((side * 0.035, 0, 0.16)), root + Vector((side * 0.012, 0, 0.36)), root + Vector((side * -0.055, 0, 0.52))]
    parts = [rp.hose(path, 0.021, "Brass", None, 10, 6)]
    parts.append(rp.disc(0.042, 0.11, "Brass", None, 14, 0.008, at=root, z=(0, 1, 0)))
    parts.append(rp.move(insulated(), rp.frame(path[1] + Vector((0, 0, -0.02)))))
    parts.append(rp.ball(0.06, "Chrome", None, path[-1] + Vector((side * -0.008, 0, 0.035)), 18, 10))
    parts.append(rp.ring(0.03, 0.01, "Copper", None, 14, 6, at=path[-1] + Vector((0, 0, -0.03)), z=(side * -0.3, 0, 1)))
    return parts, root


def insulated():
    rows = [(0, 0), (0.034, 0), (0.05, 0.025), (0.05, 0.04), (0.034, 0.06), (0.05, 0.085), (0.05, 0.10), (0.034, 0.125), (0, 0.125)]
    return rp.lathe(rows, "ColorPlastic", CERAMIC, 16, [0, 0, 0.01, 0.01, 0, 0.01, 0.01, 0, 0], 1)


rm.tk.start()
fixed = rm.part("Base", base())
for n, ((z0, z1), r) in enumerate(zip(STAGES, RADII)):
    core = rp.lathe([(0, z0 + 0.012), (0.052, z0 + 0.012), (r * 0.52, (z0 + z1) / 2), (0.052, z1 - 0.012), (0, z1 - 0.012)], "EnergyGlow", None, 20, [0, 0, 0.06, 0, 0], 3, at=(0, Y, 0))
    rm.part(f"Glow_{n}", [core], fixed)
crown = rm.part("Head", head(), fixed, (0, Y, STAGES[-1][1]))
rm.pose(crown, "Open", move=(0, 0, 0.11))
for name, side in (("Arm_L", -1), ("Arm_R", 1)):
    pieces, pivot = electrode(side)
    horn = rm.part(name, pieces, fixed, pivot)
    rm.pose(horn, "Open", turn=(0, 1, 0, side * 38))
rm.socket("Muzzle_0", (0, Y, STAGES[-1][1] + 0.26), fixed)
rm.finish("weapons/emp_shock", {"front": (-30, 14, 1.0), "chase": (180, 38, 1.0), "side": (90, 8, 1.0), "top": (25, 42, 1.0)}, act_views={"open": (20, 10, 1.0), "open close": (-15, 6, 2.0, (0, Y, 0.45))})
