# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""What both Big Rigs roll on: axles, springs, drive shafts, tanks, lamps and the toy's base plate.

Nodes that move in the game (names are read by the client, see docs/notes/assembly.md):
  Axle_F, Axle_R, Axle_R2   follow the pair of wheels at their place; origin in the middle of the axle
  Shock_*, Shaft_*          origin at the end bolted to the frame; their own -Z points at `<name>_End`
"""

import math

import bigrig_gear as G
import bigrig_kit as K
import bigrig_skin as S
import bpy
import toylib as tk
from bigrig_kit import Bag, frame, lerp, wall
from mathutils import Matrix, Vector

RED, BLUE = "ColorPlastic#c4241c", "ColorPlastic#1f5cc0"


# ---------------------------------------------------------------------------------------------
# Moving parts


def strut(bag, name, top, end, parent=None):
    """Exports a bag modelled along its own -Z axis (0 at the top) as a part that aims at `end`."""
    top, end = Vector(top), Vector(end)
    levels = S.finish(bag, name, at=(0, 0, 0))
    place = frame(top, top - end, (1, 0, 0))
    mark = bpy.data.objects.new(f"{name}_End", None)
    bpy.context.scene.collection.objects.link(mark)
    for obj in levels:
        if parent:
            obj.parent = parent[0]
            obj.matrix_parent_inverse = parent[0].matrix_world.inverted()
        obj.matrix_world = place
    mark.parent = levels[0]
    mark.location = (0, 0, -(top - end).length)
    return levels


def coil_over(length, r=0.11):
    """A damper inside a coil spring in the accent colour."""
    bag = Bag()
    bag.lathe("Chrome", [(0.035, -length), (0.035, -length * 0.35)], sides=10)
    bag.lathe("Gunmetal", [(0.06, -length * 0.6), (0.062, -0.08), (0.05, -0.05)], sides=12)
    for z in (0.0, -length):
        ring = [(0.0, 0.055 * math.cos(a), z + 0.055 * math.sin(a)) for a in [math.tau * i / 10 for i in range(10)]]
        bag.tube("ZincAlloy", ring, 0.024, 5, closed=True)
    for z in (-0.1, -length + 0.1):
        bag.lathe("ZincAlloy", [(0.05, z - 0.02), (r + 0.03, z - 0.018), (r + 0.03, z + 0.018), (0.05, z + 0.02)], sides=16)
    turns, steps = 5.0, 8
    n = int(turns * steps)
    path = [(r * math.cos(math.tau * i / steps), r * math.sin(math.tau * i / steps), lerp(-0.13, -length + 0.13, i / n)) for i in range(n + 1)]
    bag.tube("TrimPaint", path, 0.024, 5)
    return bag


def air_bag(length, r=0.19):
    """A rubber bellows with two bulges between two steel plates."""
    bag = Bag()
    prof = [(r * 0.62, 0.0), (r * 0.7, -0.03)]
    for k in range(2):
        a, b = lerp(-0.03, -length + 0.03, k / 2), lerp(-0.03, -length + 0.03, (k + 1) / 2)
        prof += [(r * q, lerp(a, b, t)) for t, q in ((0.18, 0.94), (0.5, 1.03), (0.82, 0.94), (1.0, 0.76))]
    prof += [(r * 0.62, -length)]
    bag.lathe("TireRubber", prof, sides=14)
    bag.lathe("ZincAlloy", [(r * 0.86, 0.05), (r * 0.86, -0.02), (r * 0.7, -0.025)], sides=14)
    bag.lathe("ZincAlloy", [(r * 0.8, -length - 0.03), (r * 0.8, -length + 0.03)], sides=14)
    return bag


def drive_shaft(length, r=0.075):
    """A tube with yokes and universal joints at both ends."""
    bag = Bag()
    bag.lathe("BrushedSteel", [(r * 0.6, -length + 0.16), (r, -length + 0.22), (r, -0.34), (r * 0.8, -0.3), (r * 0.8, -0.14)], sides=16)
    for z, d in ((-0.05, 1), (-length + 0.05, -1)):
        for turn in (0, math.pi / 2):
            m = Matrix.Translation((0, 0, z)) @ Matrix.Rotation(turn, 4, "Z")
            bag.cyl("Chrome", m @ Vector((-r * 1.3, 0, 0)), m @ Vector((r * 1.3, 0, 0)), 0.026, sides=8, bevel=0.0)
        for sx in (-1, 1):
            bag.box("Gunmetal", (sx * r * 1.05, 0, z - d * 0.05), (0.035, 0.09, 0.16), 0.012)
    return bag


def beam_axle(x_hub, z, rail_x, spring_z):
    """The steered front axle: a dropped I-beam under two leaf springs, king pins, tie rod. `z` is the
    height of the wheel centre, `spring_z` that of the spring eyes. Local y = 0 is the axle's place."""
    bag = Bag()
    xs = [-x_hub, -x_hub + 0.1, -rail_x - 0.22, -rail_x - 0.05, 0, rail_x + 0.05, rail_x + 0.22, x_hub - 0.1, x_hub]
    drop = [0.0, 0.0, -0.13, -0.17, -0.17, -0.17, -0.13, 0.0, 0.0]
    w, h, t = 0.09, 0.085, 0.022
    rings = []
    for x, d in zip(xs, drop):
        prof = [(-w, -h), (w, -h), (w, -h + t * 1.6), (t, -h + t * 2.6), (t, h - t * 2.6), (w, h - t * 1.6), (w, h), (-w, h), (-w, h - t * 1.6), (-t, h - t * 2.6), (-t, -h + t * 2.6), (-w, -h + t * 1.6)]
        rings.append([(x, a, z + d + b) for a, b in prof])
    bag.loft("Gunmetal", rings)
    right = Bag()
    right.cyl("ZincAlloy", (x_hub, 0, z - 0.17), (x_hub, 0, z + 0.17), 0.065, sides=14)
    right.box("Gunmetal", (x_hub - 0.02, -0.16, z - 0.1), (0.09, 0.3, 0.07), 0.02)
    right.ball("ZincAlloy", (x_hub - 0.02, -0.3, z - 0.06), 0.055, 10, 6)
    # leaf spring pack with U-bolts
    seat = z - 0.17 + h
    for i, half in enumerate((0.92, 0.7, 0.48, 0.28)):
        rows = []
        for t in (-1, -0.66, -0.33, 0, 0.33, 0.66, 1):
            y = t * half
            zz = seat + 0.05 + (3 - i) * 0.036 + (spring_z - seat - 0.15) * (y / 0.92) ** 2
            rows.append([(rail_x - 0.085, y, zz), (rail_x + 0.085, y, zz), (rail_x + 0.085, y, zz + 0.03), (rail_x - 0.085, y, zz + 0.03)])
        right.loft("BlackPlastic", rows)
    for y in (-0.09, 0.09):
        right.tube("ZincAlloy", [(rail_x - 0.115, y, seat - 0.14), (rail_x - 0.115, y, seat + 0.22), (rail_x + 0.115, y, seat + 0.22), (rail_x + 0.115, y, seat - 0.14)], 0.018, 6, corner=0.03, k=2)
    for ye in (-0.92, 0.92):
        right.cyl("Gunmetal", (rail_x - 0.1, ye, spring_z + 0.0), (rail_x + 0.1, ye, spring_z + 0.0), 0.045, sides=10, bevel=0.01)
    bag.both(right)
    bag.tube("ZincAlloy", [(-x_hub + 0.02, -0.3, z - 0.06), (x_hub - 0.02, -0.3, z - 0.06)], 0.032, 8)
    return bag


def drive_axle(x_hub, z, bag_x, bag_y, bag_z, through=False):
    """A driven axle: banjo housing with bolted cover, trailing beams that carry the air bags, brakes."""
    bag = Bag()
    tube = [(0.075, -x_hub), (0.115, -x_hub + 0.05), (0.115, -0.5), (0.15, -0.28), (0.15, 0.28), (0.115, 0.5), (0.115, x_hub - 0.05), (0.075, x_hub)]
    bag.lathe("Gunmetal", tube, (0, 0, z), (1, 0, 0), 16)
    nose = [(0.0, 0.52), (0.07, 0.52), (0.09, 0.5), (0.1, 0.4), (0.16, 0.28), (0.26, 0.12), (0.29, 0.0)]
    bag.lathe("Gunmetal", [(0.29, -0.02)] + [(0.31, -0.02), (0.31, 0.03)] + nose[::-1][1:], (0, 0, z), (0, 1, 0), 18)
    bag.lathe("Chrome", [(0.29, -0.02), (0.28, -0.07), (0.23, -0.15), (0.12, -0.205), (0, -0.215)], (0, 0, z), (0, 1, 0), 18)
    for i in range(10):
        a = math.tau * (i + 0.5) / 10
        bag.rivet("ZincAlloy", (0.285 * math.cos(a), -0.055, z + 0.285 * math.sin(a)), (0.3 * math.cos(a), -1, 0.3 * math.sin(a)), 0.026, 0.026, 6)
    if through:  # the shaft to the next axle comes out at the back
        bag.lathe("Gunmetal", [(0.12, -0.1), (0.1, -0.3), (0.08, -0.4)], (0, 0, z + 0.05), (0, 1, 0), 14)
    right = Bag()
    # trailing beam from the axle down to the air bag's seat
    path = [(bag_x, 0.2, z - 0.1), (bag_x, 0.0, z - 0.14), (bag_x, bag_y * 0.55, bag_z - 0.05), (bag_x, bag_y - 0.16, bag_z - 0.05)]
    rows = [[(x - 0.075, y, q - 0.045), (x + 0.075, y, q - 0.045), (x + 0.075, y, q + 0.045), (x - 0.075, y, q + 0.045)] for x, y, q in path]
    right.loft("Gunmetal", rows)
    for y in (-0.13, 0.13):
        right.tube("ZincAlloy", [(bag_x - 0.1, y, z - 0.2), (bag_x - 0.1, y, z + 0.13), (bag_x + 0.1, y, z + 0.13), (bag_x + 0.1, y, z - 0.2)], 0.018, 6, corner=0.04, k=2)
    # brake chamber
    right.lathe("ZincAlloy", [(0.0, 0.0), (0.09, 0.0), (0.1, 0.03), (0.1, 0.08), (0.115, 0.085), (0.115, 0.11), (0.1, 0.115), (0.085, 0.19), (0, 0.2)], (0.42, -0.13, z + 0.12), (0, -1, 0.3), 14)
    bag.both(right)
    return bag


def running_gear(front_y, rear_ys, wheel_r, rail_x, rail_z0, shaft_y):
    """Builds every moving node under a truck: three axles, two coil-overs, four air bags, two shafts.
    `shaft_y` is where the first shaft leaves the gearbox."""
    z = wheel_r
    S.finish(moved(beam_axle(1.12, z, rail_x, 1.2), front_y), "Axle_F", at=(0, front_y, z))
    bag_dy, bag_z = -0.42, 0.6
    axles = []
    for name, y, through in (("Axle_R", rear_ys[0], True), ("Axle_R2", rear_ys[1], False)):
        axles.append(S.finish(moved(drive_axle(0.84, z, rail_x, bag_dy, bag_z, through), y), name, at=(0, y, z)))
    for sx, side in ((-1, "L"), (1, "R")):
        top, end = Vector((sx * 0.92, front_y + 0.34, 1.62)), Vector((sx * 0.9, front_y + 0.02, 0.84))
        strut(coil_over((top - end).length, 0.095), f"Shock_F{side}", top, end)
        for k, y in enumerate(rear_ys):
            top, end = Vector((sx * rail_x, y + bag_dy, rail_z0 + 0.03)), Vector((sx * rail_x, y + bag_dy, bag_z))
            strut(air_bag((top - end).length), f"Shock_R{side}_Bag{k}", top, end)
    a, b = Vector((0, shaft_y, 1.18)), Vector((0, rear_ys[0] + 0.5, z))
    strut(drive_shaft((a - b).length), "Shaft_R", a, b)
    a, b = Vector((0, rear_ys[0] - 0.4, z + 0.05)), Vector((0, rear_ys[1] + 0.5, z))
    strut(drive_shaft((a - b).length), "Shaft_R2", a, b, parent=axles[0])


def moved(bag, y):
    return Bag().extend(bag, Matrix.Translation((0, y, 0)))


# ---------------------------------------------------------------------------------------------
# Frame, hitch, exhaust


def ladder_frame(rail_x, z0, z1, y0, y1, members, rivets):
    """Two channel rails with cross members and rivet pairs."""
    bag, right = Bag(), Bag()
    xo, xi, t = rail_x + 0.1, rail_x - 0.1, 0.04
    prof = [(xo, z0), (xo, z1), (xi, z1), (xi, z1 - t), (xo - t, z1 - t), (xo - t, z0 + t), (xi, z0 + t), (xi, z0)]
    right.loft("BlackPlastic", [[(x, y, z) for x, z in prof] for y in (y0, y1)])
    for y in rivets:
        for z in (z0 + 0.09, z1 - 0.09):
            right.rivet("ZincAlloy", (xo, y, z), (1, 0, 0), 0.032, 0.026)
    bag.both(right)
    for y in members:
        bag.box("BlackPlastic", (0, y, (z0 + z1) / 2), (xo * 2 - 0.06, 0.14, 0.2), 0.02)
    return bag


def pintle(bag, y, mount):
    """The hook a trailer hangs on: a bolted plate, the horn, and the latch above it."""
    back = (0, -1, 0)
    bag.box("Gunmetal", (0, y - 0.02, mount.z), (0.44, 0.07, 0.4), 0.03)
    for x in (-0.16, 0.16):
        for z in (-0.14, 0.14):
            bag.bolt("ZincAlloy", (x, y - 0.05, mount.z + z), back, 0.03, 0.028, washer=False)
    hook = [(0, y - 0.03, mount.z), (0, mount.y - 0.06, mount.z), (0, mount.y - 0.13, mount.z + 0.06), (0, mount.y - 0.11, mount.z + 0.14)]
    bag.tube("Gunmetal", hook, 0.055, 10, corner=0.05)
    bag.tube("ZincAlloy", [(0, y - 0.04, mount.z + 0.13), (0, mount.y - 0.07, mount.z + 0.17)], 0.03, 8)


def stack(foot, top, slot="Chrome"):
    """An exhaust stack on the right side: muffler behind a perforated heat shield, turned-out tip."""
    bag = Bag()
    x, y, z0 = foot
    r = 0.095
    bag.lathe(slot, [(0.0, z0 - 0.02), (0.125, z0 - 0.02), (0.13, z0 + 0.02), (0.13, z0 + 0.09), (r, z0 + 0.1), (r, z0 + 0.22), (0.15, z0 + 0.3), (0.155, z0 + 1.42), (r, z0 + 1.52), (r, top - 0.42)], (x, y, 0), sides=22)
    # the tip bends outwards and back; its mouth is open
    path = K.fillet([(x, y, top - 0.44), (x, y, top - 0.16), (x + 0.03, y - 0.27, top + 0.04)], 0.22, 6, closed=False)
    path = [Vector(p) for p in path]
    cross = K.transported(path)
    outer, inner = [], []
    for p, (a, b) in zip(path, cross):
        for ring, q in ((outer, r), (inner, r - 0.022)):
            ring.append([p + (a * math.cos(math.tau * j / 18) + b * math.sin(math.tau * j / 18)) * q for j in range(18)])
    bag.loft(slot, outer + [outer[-1][:]] + inner[::-1][:3], caps=False)
    end = inner[-3]
    bag.loft("InteriorDark", [end, [p + (path[-4] - path[-3]) * 0.3 for p in end]])
    # heat shield: a curved plate held off the muffler, with slots
    n = 14
    a0, a1 = math.radians(-110), math.radians(110)
    face = math.radians(0)

    def arc(rad, z):
        return [(x + rad * math.cos(face + lerp(a0, a1, i / n)), y + rad * math.sin(face + lerp(a0, a1, i / n)), z) for i in range(n + 1)]

    s0, s1 = z0 + 0.38, z0 + 1.36
    rings = [arc(0.186, z) + arc(0.166, z)[::-1] for z in (s0, s0 + 0.02, s1 - 0.02, s1)]
    bag.loft(slot, rings)
    for i in range(5):
        a = face + math.radians(-72 + 36 * i)
        for k in range(5):
            z = lerp(s0 + 0.13, s1 - 0.13, k / 4)
            m = frame((x + 0.186 * math.cos(a), y + 0.186 * math.sin(a), z), (math.cos(a), math.sin(a), 0), (0, 0, 1))
            bag.box("InteriorDark", (0, 0, -0.003), (0.13, 0.036, 0.012), 0.0, m=m)
    for z in (s0 + 0.03, s1 - 0.03):
        bag.lathe(slot, [(0.186, z - 0.022), (0.2, z - 0.022), (0.2, z + 0.022), (0.186, z + 0.022)], (x, y, 0), sides=22, loop=True)
    return bag


# ---------------------------------------------------------------------------------------------
# Tanks and lamps


def drum(bag, slot, a, b, r, dome=0.07, sides=28, seam=True):
    """A pressure vessel with domed ends and a weld seam at each end."""
    a, b = Vector(a), Vector(b)
    h = (b - a).length
    prof = [(0, 0), (r * 0.45, dome * 0.12), (r * 0.8, dome * 0.5), (r * 0.96, dome)]
    if seam:
        prof += [(r + 0.012, dome + 0.01), (r + 0.012, dome + 0.04), (r, dome + 0.055)]
    full = prof + [(q, h - y) for q, y in prof[::-1]]
    bag.lathe(slot, full, a, b - a, sides)


def strap(bag, slot, center, axis, r, width, clamp_at=(0, 0, 1), thick=0.02):
    """A band around a drum with a clamp screw. `clamp_at` is the direction of the screw."""
    prof = [(r - 0.01, -width / 2), (r + thick, -width / 2), (r + thick, width / 2), (r - 0.01, width / 2)]
    bag.lathe(slot, prof, center, axis, 28, loop=True)
    c, d = Vector(center), Vector(clamp_at).normalized()
    m = frame(c + d * (r + 0.03), d, axis)
    bag.box("ZincAlloy", (0, 0, 0), (width * 0.8, 0.12, 0.05), 0.012, m=m)
    bag.cyl("Chrome", m @ Vector((0, -0.09, 0.012)), m @ Vector((0, 0.09, 0.012)), 0.018, sides=6, bevel=0.0)


def round_lamp(bag, at, n, r, lens, bezel="Chrome", depth=0.06):
    """A lamp with housing, bezel and lens, set on a surface. A headlight stands on a short barrel, so that
    its bowl has room in front of that surface."""
    m = frame(at, n)
    burning = lens == "HeadlightLens"
    lift = r * 0.42 if burning else 0.0
    housing = [(r * 0.8, -depth), (r + 0.01, -depth * 0.6), (r + 0.01, 0.01 + lift)]
    bag.lathe("BlackPlastic", housing + ([(r - 0.012, 0.01 + lift), (r - 0.012, 0.002)] if burning else []), sides=20, m=m)
    rim = [(r - 0.025, -0.015), (r + 0.02, -0.015), (r + 0.024, 0.018), (r + 0.004, 0.036), (r - 0.022, 0.026)]
    bag.lathe(bezel, [(q, h + lift) for q, h in rim], sides=22, loop=True, m=m)
    if burning:
        G.lamp_bowl(bag, m @ Matrix.Translation((0, 0, lift + 0.012)), r - 0.018, lift, 22)
        return
    # a coloured lens is moulded in steps: a flat rim, a groove and a dome in the middle
    bag.lathe(lens, [(0, -0.02), (r - 0.02, -0.02), (r - 0.02, 0.014), (r * 0.68, 0.026), (r * 0.6, 0.014), (r * 0.36, 0.036), (0, 0.044)], sides=20, m=m)


def gladhand(bag, at, n, color):
    """The coupling of an air line."""
    m = wall(at, n)
    bag.box("ZincAlloy", (0, 0, 0.02), (0.13, 0.13, 0.06), 0.012, m=m)
    bag.lathe(color, [(0.05, 0.03), (0.05, 0.08), (0.03, 0.1)], sides=12, m=m)


def curly_line(bag, slot, top, bottom, r=0.06, turns=9, wire=0.018, steps=9):
    """A coiled air line that hangs between two points."""
    top, bottom = Vector(top), Vector(bottom)
    n = turns * steps
    path = [top + Vector((0, 0, 0.0))]
    for i in range(n + 1):
        a = math.tau * i / steps
        t = 0.08 + 0.84 * i / n
        path.append(top.lerp(bottom, t) + Vector((r * math.cos(a), r * math.sin(a), 0)))
    path.append(bottom)
    bag.tube(slot, path, wire, 5)


# ---------------------------------------------------------------------------------------------
# The toy's underside


def base_plate(bag, outline, z, lines, text_y, rivets_at, peg_at, thick=0.09):
    """Die-cast base with raised letters, two fat rivets and the hole for the peg of the shop display.

    `outline` is a list of (x, y); `z` is the height of the plate's underside; `lines` are (words, x, size)."""
    bag.prism("ZincAlloy", outline, Matrix.Translation((0, 0, z)), thick, 0.025)
    down = (0, 0, -1)
    for words, x, size in lines:
        bag.text("ZincAlloy", words, frame((x, text_y, z), down, (0, 1, 0)), size, 0.045, 1.05)
    for x, y in rivets_at:
        bag.lathe("ZincAlloy", [(0.2, -0.01), (0.2, 0.03), (0.17, 0.045)], (x, y, z), down, 22)
        bag.lathe("BrushedSteel", [(0.13, 0.03), (0.13, 0.06), (0.105, 0.095), (0.05, 0.112), (0, 0.115)], (x, y, z), down, 18)
    x, y = peg_at
    bag.lathe("ZincAlloy", [(0.09, -0.01), (0.15, -0.01), (0.15, 0.04), (0.13, 0.055), (0.09, 0.055)], (x, y, z), down, 20, loop=True)
    bag.lathe("InteriorDark", [(0, -0.012), (0.095, -0.012), (0.095, 0.01), (0, 0.01)], (x, y, z), down, 18)


def gearbox(bag, y0, y1, z, w=0.42):
    """A ribbed gearbox moulded onto the base plate, bell housing to the front."""
    rings = []
    for y, s, d in ((y1, 1.12, 0.36), (y1 - 0.05, 1.18, 0.4), (y1 - 0.3, 0.9, 0.3), (lerp(y0, y1, 0.45), 0.8, 0.28), (y0 + 0.2, 0.7, 0.25), (y0, 0.5, 0.2)):
        hw = w * s
        rings.append([(-hw, y, z + 0.1), (-hw, y, z - d * 0.55), (-hw * 0.62, y, z - d), (hw * 0.62, y, z - d), (hw, y, z - d * 0.55), (hw, y, z + 0.1)])
    bag.loft("ZincAlloy", rings)
    for i in range(4):
        y = lerp(y0 + 0.24, y1 - 0.38, i / 3)
        bag.box("ZincAlloy", (0, y, z - 0.15), (w * 1.8, 0.045, 0.34), 0.012)
    bag.lathe("Gunmetal", [(0.0, 0.0), (0.12, 0.0), (0.12, 0.1), (0.08, 0.13), (0, 0.13)], (0, y0 + 0.03, z - 0.09), (0, -1, 0), 16)
