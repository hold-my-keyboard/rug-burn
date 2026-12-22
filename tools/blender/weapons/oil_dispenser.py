# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Oil dispenser: a lying drum of SLICK with a brass tap, a boiler gauge and a duck-bill spreader.

Mounted at the tail: the mounting face is y = 0, everything hangs behind it. The lever `Tap` turns a quarter at each
shot, the oil column `Level` in the gauge sinks as the drum empties.
"""

import math

import itemkit as kit
import toymodel as rm
import toyparts as rp
from globs import OIL
from mathutils import Vector

DRUM = "#1d2126"
AMBER = "#f0a21a"
CREAM = "#f3ecd9"
RED = "#d3221b"
Y, Z, R = -0.53, 0.15, 0.345
ACROSS = (1, 0, 0)


def on_drum(x, degrees, lift=0.0):
    """A point on the drum: 0 degrees looks to the rear, 90 is the top."""
    a = rp.math.radians(degrees)
    return Vector((x, Y - (R + lift) * rp.math.cos(a), Z + (R + lift) * rp.math.sin(a)))


def drum():
    hoop, end = 0.33, 0.615
    side = [(0, -end + 0.05), (R - 0.045, -end + 0.05), (R - 0.02, -end), (R + 0.012, -end), (R + 0.02, -end + 0.018), (R, -end + 0.042)]
    for h in (-hoop, hoop):
        side += [(R, h - 0.04), (R + 0.024, h - 0.014), (R + 0.024, h + 0.014), (R, h + 0.04)]
    side += [(r, -h) for r, h in reversed(side[:6])]
    parts = [rp.lathe(side, "EnamelMetal", DRUM, 48, at=(0, Y, Z), z=ACROSS)]
    band = [(R - 0.02, -0.285), (R + 0.006, -0.285), (R + 0.006, 0.285), (R - 0.02, 0.285)]
    parts.append(rp.lathe(band, "EnamelMetal", AMBER, 48, closed=True, at=(0, Y, Z), z=ACROSS))
    for x in (-0.262, 0.262):
        parts.append(rp.lathe([(R - 0.01, x - 0.008), (R + 0.011, x - 0.008), (R + 0.011, x + 0.008), (R - 0.01, x + 0.008)], "EnamelMetal", DRUM, 48, closed=True, at=(0, Y, Z), z=ACROSS))
    # The name, bent over the back of the drum where the player looks at it.
    name = [rp.text("SLICK", 0.142, 0.02, "EnamelMetal", DRUM, font="BlackItalic", spacing=1.05)]
    parts += rp.wrap_across(name, R + 0.005, (0, Y, Z), 31)
    # A drop on both heads.
    for side_x in (-1, 1):
        spot = (side_x * (end - 0.05), Y, Z)
        parts.append(rp.move(rp.disc(0.205, 0.024, "EnamelMetal", AMBER, 48, 0.006), rp.facing(spot, (side_x, 0, 0))))
        parts.append(rp.on_surface(drop(), 0.018, "EnamelMetal", DRUM, at=(spot[0] + side_x * 0.012, Y, Z), normal=(side_x, 0, 0), edge=0.004))
    return parts


def drop(tip=0.17, center=-0.042, r=0.1, steps=30):
    """Outline of a drop, counterclockwise from its tip: a circle whose upper half is drawn out to a point."""
    points = []
    for i in range(steps):
        a = math.tau * i / steps
        # 1 at the tip, 0 from the sides downwards.
        up = max(math.cos(a), 0.0)
        y = center + r * math.cos(a) + (tip - center - r) * up ** 2.6
        points.append((-r * math.sin(a) * (1.0 - 0.52 * up ** 2), y))
    return points


# Middle, pitch of the flow below horizontal, half width, half thickness, squareness.
BILL = [((-0.83, -0.135), 82, 0.078, 0.078, 2.0), ((-0.842, -0.215), 70, 0.095, 0.074, 2.1), ((-0.875, -0.285), 48, 0.23, 0.062, 2.5),
        ((-0.94, -0.335), 32, 0.43, 0.052, 3.2), ((-1.04, -0.385), 25, 0.60, 0.044, 4.0), ((-1.13, -0.424), 23, 0.665, 0.043, 4.6)]


def bill_ring(section, grow=0.0, back=0.0, count=40):
    (y, z), pitch, rx, ry, power = section
    a = rp.math.radians(pitch)
    flow, lift = Vector((0, -rp.math.cos(a), -rp.math.sin(a))), Vector((0, -rp.math.sin(a), rp.math.cos(a)))
    middle = Vector((0, y, z)) - flow * back
    return [middle + Vector((p[0], 0, 0)) + lift * p[1] for p in rp.squircle(rx + grow, ry + grow, power, count)]


def bill_top(section, share, lift_by=0.0):
    """A point on the upper face, `share` -1..1 of the way to the edge."""
    (y, z), pitch, rx, ry, power = section
    a = rp.math.radians(pitch)
    h = ry * (1 - abs(share) ** power) ** (1 / power) + lift_by
    return Vector((share * rx, y - rp.math.sin(a) * h, z + rp.math.cos(a) * h))


def spreader():
    mouth = BILL[-1]
    skin = [bill_ring(s) for s in BILL] + [bill_ring(mouth, -0.012, -0.004), bill_ring(mouth, -0.014, 0.07)]
    parts = [rp.loft(skin, "ZincAlloy")]
    # A rolled lip, ribs that fan out, and vanes in the mouth.
    lip = [bill_ring(mouth, 0.012, 0.045), bill_ring(mouth, 0.014, 0.03), bill_ring(mouth, 0.014, 0.0), bill_ring(mouth, 0.008, -0.008), bill_ring(mouth, -0.013, -0.008), bill_ring(mouth, -0.013, 0.04)]
    parts.append(rp.loft(lip, "EnamelMetal", AMBER))
    for share in (-0.78, -0.4, 0.0, 0.4, 0.78):
        path = [bill_top(s, share, 0.002) for s in BILL[2:]]
        path[-1] = path[-1].lerp(path[-2], 0.6)
        parts.append(rp.hose(path, 0.013, "ZincAlloy", None, 6, 3))
    a = rp.math.radians(mouth[1])
    flow = Vector((0, -rp.math.cos(a), -rp.math.sin(a)))
    for k in range(9):
        spot = Vector(((k - 4) * 0.135, *mouth[0])) - flow * 0.045
        parts.append(rp.box((0.014, 0.075, 0.062), "ZincAlloy", None, spot, 0.004, 1, z=(0, -flow.z, flow.y)))
    black = rp.slab(rp.rect(1.27, 0.052, 0.02), 0.02, *OIL, at=Vector((0, *mouth[0])) - flow * 0.055, z=flow, x=ACROSS)
    parts.append(black)
    # Oil that hangs from the lip.
    drops = []
    for x, length, r in ((-0.47, 0.15, 0.032), (-0.40, 0.05, 0.026), (-0.13, 0.08, 0.028), (0.18, 0.19, 0.034), (0.25, 0.07, 0.026), (0.51, 0.10, 0.03)):
        top = (x, mouth[0][0] - 0.004, mouth[0][1] - 0.03)
        drops += [(top, r * 1.05), ((x - 0.035, top[1] + 0.006, top[2] + 0.002), r * 0.8), ((x + 0.035, top[1] + 0.006, top[2] + 0.002), r * 0.8)]
        drops += rp.drip(top, length, r)
    parts.append(rp.goo(drops, *OIL, 0.018, 1100))
    return parts


GAUGE_X = 0.495
GAUGE = Vector((GAUGE_X, Y - R - 0.075, Z))


def gauge():
    """A boiler gauge: two brass elbows, a guard of two rods and a white back that shows the black column."""
    parts = []
    for side in (-1, 1):
        z = GAUGE.z + side * 0.205
        inner = Vector((GAUGE_X, Y - (R * R - 0.205 * 0.205) ** 0.5 + 0.03, z))
        outer = Vector((GAUGE_X, GAUGE.y, z))
        parts.append(rp.rod(inner, outer + Vector((0, -0.045, 0)), 0.034, "Brass", None, 14, 0.008))
        parts.append(rp.rod(outer + Vector((0, 0, -side * 0.05)), outer + Vector((0, 0, side * 0.05)), 0.047, "Brass", None, 6, 0.008))
        parts.append(rp.ball(0.03, "Brass", None, outer + Vector((0, 0, side * 0.055)), 12, 6))
    strip = rp.slab(rp.rect(0.064, 0.31, 0.012), 0.014, "ColorPlastic", CREAM, at=GAUGE + Vector((0, 0.03, 0)), z=(0, -1, 0), x=ACROSS)
    parts.append(strip)
    for k in range(5):
        parts.append(rp.box((0.022, 0.012, 0.008), "ColorPlastic", RED, GAUGE + Vector((-0.02, 0.022, -0.12 + 0.06 * k)), 0.002, 1))
    for x in (-0.036, 0.036):
        parts.append(rp.rod(GAUGE + Vector((x, -0.012, -0.17)), GAUGE + Vector((x, -0.012, 0.17)), 0.007, "Brass", None, 8))
    return parts


def base():
    parts = kit.rear_bracket(0.96, 0.72, -0.03, 0.42, 0.9, -0.36)
    parts += drum()
    # Cradles and tension straps.
    for x in (-0.42, 0.42):
        saddle = [(-0.30, -0.36)] + [(0.355 * rp.math.cos(rp.math.radians(d)), Z + 0.355 * rp.math.sin(rp.math.radians(d))) for d in range(215, 326, 11)] + [(0.30, -0.36)]
        saddle = [(-0.33, -0.36), (0.33, -0.36)] + list(reversed(saddle[1:-1]))
        parts.append(rp.slab(saddle, 0.07, "EnamelMetal", kit.STEEL, edge=0.01, at=(x, Y, 0), z=ACROSS, x=(0, 1, 0)))
        parts.append(rp.lathe([(R - 0.01, -0.03), (R + 0.014, -0.03), (R + 0.014, 0.03), (R - 0.01, 0.03)], "BrushedSteel", None, 48, closed=True, at=(x, Y, Z), z=ACROSS))
        top = on_drum(x, 112, 0.03)
        parts.append(rp.box((0.052, 0.09, 0.05), "ZincAlloy", None, top, 0.012, 2, z=on_drum(0, 112) - on_drum(0, 112, -0.3)))
        parts.append(rp.rod(on_drum(x, 98, 0.034), on_drum(x, 126, 0.034), 0.013, "Chrome", None, 8))
    # Filler neck, brass cap with grip notches, and what was spilled.
    neck = on_drum(-0.17, 74)
    up = (neck - Vector((-0.17, Y, Z))).normalized()
    parts.append(rp.lathe([(0, -0.03), (0.088, -0.03), (0.088, 0.02), (0.07, 0.035), (0.07, 0.05), (0, 0.05)], "ZincAlloy", None, 24, at=neck, z=up))
    parts.append(rp.lathe([(0, 0.03), (0.085, 0.03), (0.085, 0.085), (0.07, 0.10), (0.03, 0.102), (0, 0.102)], "Brass", None, 24, [0, 0.006, 0.01, 0.01, 0, 0], at=neck, z=up))
    for k in range(12):
        a = rp.TAU * k / 12
        spin = rp.frame(neck, up) @ rp.turn(30 * k)
        parts.append(rp.move(rp.rod((0.083, 0, 0.034), (0.083, 0, 0.083), 0.012, "Brass", None, 6), spin))
    # What ran over when somebody filled it up: one long run and a short one. (degrees on the drum, x, radius)
    spill = []
    for run in (((72, -0.25, 0.034), (62, -0.267, 0.034), (46, -0.27, 0.026), (32, -0.269, 0.027), (22, -0.27, 0.038)),
                ((66, -0.23, 0.036), (63, -0.17, 0.037), (65, -0.10, 0.032)), ((63, -0.14, 0.03), (54, -0.137, 0.031))):
        for (d0, x0, r0), (d1, x1, r1) in zip(run, run[1:]):
            steps = max(2, round(math.hypot(math.radians(d1 - d0) * R, x1 - x0) / 0.02))
            spill += [(tuple(on_drum(x0 + (x1 - x0) * k / steps, d0 + (d1 - d0) * k / steps, 0.002)), r0 + (r1 - r0) * k / steps) for k in range(steps + 1)]
    parts.append(rp.goo(spill, *OIL, 0.018, 800))
    parts += gauge()
    # Tap: flange, body and the neck of the spreader.
    root = on_drum(0, -48)
    out = (root - Vector((0, Y, Z))).normalized()
    parts.append(rp.lathe([(0, -0.04), (0.115, -0.04), (0.115, 0.012), (0.075, 0.03), (0.055, 0.06), (0.055, 0.12), (0, 0.12)], "Brass", None, 6, at=root, z=out))
    parts.append(rp.ball(0.098, "Brass", None, (0, -0.832, -0.10), 20, 10))
    parts.append(rp.lathe([(0, 0), (0.092, 0), (0.092, 0.05), (0, 0.05)], "Brass", None, 6, 0.0, at=(0, -0.832, -0.205)))
    parts.append(rp.lathe([(0, 0.05), (0.052, 0.05), (0.052, 0.115), (0.04, 0.13), (0, 0.13)], "Brass", None, 18, [0, 0, 0.008, 0.006, 0], at=(0, -0.832, -0.10), z=VALVE))
    parts += spreader()
    # Two stays hold the bill.
    for x in (-0.42, 0.42):
        parts.append(rp.rod((x, -0.80, -0.33), bill_top(BILL[4], x / BILL[4][2], -0.02), 0.018, "ZincAlloy", None, 8))
    return parts


VALVE = Vector((0, -1, 0.42)).normalized()


def lever():
    """A red T-handle, lying across while the tap is shut."""
    spot = Vector((0, -0.832, -0.10)) + VALVE * 0.135
    m = rp.facing(spot, VALVE)
    parts = [rp.lathe([(0, -0.02), (0.045, -0.02), (0.045, 0.03), (0.03, 0.045), (0, 0.045)], "ColorPlastic", RED, 18, [0, 0, 0.008, 0.006, 0])]
    grip = rp.fillet([(-0.215, -0.03), (-0.04, -0.045), (0.04, -0.045), (0.215, -0.03), (0.215, 0.03), (0.04, 0.045), (-0.04, 0.045), (-0.215, 0.03)], 0.026, 3)
    parts.append(rp.slab(grip, 0.036, "ColorPlastic", RED, edge=0.012, steps=2, at=(0, 0, 0.012)))
    parts.append(rp.screw((0, 0, 0.044), (0, 0, 1), 0.024))
    return [rp.move(p, m) for p in parts], spot


rm.tk.start()
fixed = rm.part("Base", base())
pieces, pivot = lever()
handle = rm.part("Tap", pieces, fixed, pivot)
rm.pose(handle, "Open", turn=(*VALVE, 90))
low = GAUGE.z - 0.155
column = rm.part("Level", [
    rp.rod((GAUGE_X, GAUGE.y + 0.002, low), (GAUGE_X, GAUGE.y + 0.002, low + 0.275), 0.019, *OIL, 12),
    rp.lathe([(0, 0), (0.022, 0), (0.022, 0.016), (0, 0.016)], "ColorPlastic", AMBER, 12, at=(GAUGE_X, GAUGE.y + 0.002, low + 0.265))], fixed, (GAUGE_X, GAUGE.y, low))
rm.pose(column, "Low", scale=(1, 1, 0.12))
rm.socket("Muzzle_0", (0, -1.2, -0.46), fixed, (0, -1, -0.5))
rm.finish("weapons/oil_dispenser", {"rear": (150, 20, 1.0), "chase": (180, 38, 1.0), "side": (90, 8, 1.0), "front": (-30, 22, 1.0), "tap": (165, 8, 2.0, (0.1, -0.85, -0.05))}, act_views={"open": (195, 14, 1.4)})
