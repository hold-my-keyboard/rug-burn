# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ram plow: a riveted blade with a bolted cutting edge, spikes and a steel ruler along the top.

Mounted at the nose: the mounting face is y = 0. Cars differ far too much for one blade, so there are three files,
named after the front mount of the cars they fit (`asset_gen::tactical` picks one and moves `Blade` up or down on
its rails by the last bit). `Thrust` shoots forward on four hydraulic rams while the plow shoves.
"""

import itemkit as kit
import toymodel as rm
import toyparts as rp
from mathutils import Vector

ORANGE = "#e2571a"
BLACK = "#17181b"
CREAM = "#f3ecd9"
RAIL_X = 0.30
STROKE = 0.26

# Name: width, height of the mount above the floor and of the blade's top above the mount, how far the rails stand in
# front of the mount and how much the halves are swept back in degrees. All lengths at scale 1. The buggies and
# monster trucks steer with big wheels right behind the blade, so theirs stand further out and are flatter.
VARIANTS = {
    "ram_plow": (3.15, 0.76, 0.40, 0.47, 13),
    "ram_plow_wide": (4.25, 1.15, 0.30, 0.62, 10),
    "ram_plow_tall": (4.15, 1.70, -0.12, 0.82, 8),
}
CLEARANCE = 0.17


class Blade:
    """The curved board: positions on it by distance from the middle, height and side."""

    def __init__(self, width, mount, top, rail, sweep):
        self.rail, self.sweep = rail, rp.math.radians(sweep)
        self.half = width / 2 / rp.math.cos(self.sweep)
        self.low, self.top = CLEARANCE - mount, top
        # Front face: height and how far it reaches forward. The middle is straight, for the painted arrows.
        h = self.top - self.low
        self.line = rp.fillet([(0.115, self.low + 0.10), (0.0, self.low + 0.27), (-0.012, self.low + 0.55 * h), (0.0, self.top - 0.20), (0.115, self.top)], [0, 0.35, 0.5, 0.35, 0], 5, False)
        self.y = self.rail + 0.14

    def reach(self, z):
        for (y0, z0), (y1, z1) in zip(self.line, self.line[1:]):
            if z0 <= z <= z1:
                return y0 + (y1 - y0) * (z - z0) / (z1 - z0)
        return self.line[0][0] if z < self.line[0][1] else self.line[-1][0]

    def normal(self, z, side):
        slope = (self.reach(z + 0.01) - self.reach(z - 0.01)) / 0.02
        c, s = rp.math.cos(self.sweep), rp.math.sin(self.sweep)
        return Vector((side * s, c, -slope)).normalized()

    def at(self, s, z, out=0.0):
        """`s` runs along the blade from the middle, negative to the left."""
        side = 1 if s >= 0 else -1
        y = self.reach(z)
        along = Vector((side * rp.math.cos(self.sweep), -rp.math.sin(self.sweep), 0))
        out_dir = Vector((side * rp.math.sin(self.sweep), rp.math.cos(self.sweep), 0))
        return Vector((0, self.y, z)) + along * abs(s) + out_dir * y + self.normal(z, side) * out

    def wing(self, side):
        """The matrix whose Z axis runs along one half: outlines in (reach, height) become long shapes."""
        along = Vector((side * rp.math.cos(self.sweep), -rp.math.sin(self.sweep), 0))
        out = Vector((side * rp.math.sin(self.sweep), rp.math.cos(self.sweep), 0))
        return along, out

    def long(self, outline, s0, s1, slot, color=None, holes=(), edge=0.01, side=1, steps=1):
        along, out = self.wing(side)
        obj = rp.slab(outline, s1 - s0, slot, color, holes, edge, steps)
        m = rp.Matrix((out, Vector((0, 0, 1)), along)).transposed().to_4x4()
        m.translation = Vector((0, self.y, 0)) + along * (s0 + s1) / 2
        if m.determinant() < 0:
            # A left wing: mirror the outline instead of the solid.
            for poly in obj.data.polygons:
                poly.flip()
        return rp.move(obj, m)


def base(b):
    parts = [rp.slab(rp.rect(1.12, 0.60, 0.08, (0, 0.02)), 0.06, "EnamelMetal", kit.STEEL, [rp.slot_hole(0.4, 0.12, (0, 0.02), 0, 6)], 0.013, 2, at=(0, 0.03, 0), z=(0, -1, 0), x=(1, 0, 0))]
    for x in (-0.48, 0.48):
        for z in (-0.20, 0.24):
            parts.append(rp.bolt((x, 0.058, z), (0, 1, 0), 0.05, 0.045))
    # Two rams per side: thick barrels with gland nuts and oil hoses.
    for x in (-RAIL_X, RAIL_X):
        for z in (-0.17, 0.21):
            parts.append(rp.box((0.13, 0.09, 0.15), "ZincAlloy", None, (x, 0.085, z), 0.02))
            parts.append(rp.rod((x, 0.10, z), (x, 0.30, z), 0.062, "EnamelMetal", "#eeb41c", 20, 0.012))
            parts.append(rp.lathe([(0.03, 0.285), (0.07, 0.285), (0.07, 0.325), (0.05, 0.34), (0.03, 0.34)], "ZincAlloy", None, 18, [0, 0.008, 0.008, 0.006, 0], closed=True, at=(x, 0, z), z=(0, 1, 0)))
        side = 1 if x > 0 else -1
        parts.append(rp.hose([(x + side * 0.05, 0.22, 0.21), (x + side * 0.15, 0.23, 0.20), (x + side * 0.17, 0.21, 0.02), (x + side * 0.15, 0.22, -0.16), (x + side * 0.05, 0.22, -0.17)], 0.019, "BlackPlastic", None, 8, 6))
        parts.append(rp.hose([(x - side * 0.03, 0.17, 0.255), (x - side * 0.06, 0.17, 0.33), (x - side * 0.13, 0.12, 0.31), (x - side * 0.16, 0.05, 0.20)], 0.019, "BlackPlastic", None, 8, 6))
        for z in (-0.17, 0.21):
            parts.append(rp.rod((x + side * 0.045, 0.22, z), (x + side * 0.09, 0.222, z), 0.026, "Brass", None, 6, 0.004))
    # Pressure gauge between the rams.
    parts.append(rp.rod((0, 0.05, 0.20), (0, 0.13, 0.20), 0.022, "Brass", None, 8))
    m = rp.frame((0, 0.13, 0.26), (0, -0.35, 1))
    face = [rp.lathe([(0, -0.03), (0.085, -0.03), (0.095, 0.0), (0.095, 0.02), (0.078, 0.02), (0.078, 0.008), (0, 0.008)], "Chrome", None, 28, [0, 0.01, 0.006, 0.006, 0, 0, 0], 2),
            rp.disc(0.077, 0.008, "ColorPlastic", CREAM, 24, 0, at=(0, 0, 0.009)),
            rp.box((0.006, 0.075, 0.006), "ColorPlastic", "#d3221b", (0.012, 0.012, 0.0145), 0.001, 1, x=(1, 0.5, 0))]
    parts += [rp.move(p, m) for p in face]
    return parts


def thrust(b):
    """Rods, the cross frame and two vertical rails for the blade."""
    parts = []
    low = min(b.low + 0.20, -0.34)
    for x in (-RAIL_X, RAIL_X):
        for z in (-0.17, 0.21):
            parts.append(rp.rod((x, 0.14, z), (x, b.rail, z), 0.036, "Chrome", None, 18))
            parts.append(rp.lathe([(0, 0), (0.06, 0), (0.06, 0.03), (0, 0.03)], "ZincAlloy", None, 6, at=(x, b.rail - 0.075, z), z=(0, 1, 0)))
        # An upright channel.
        web = [(-0.075, -0.045), (0.075, -0.045), (0.075, 0.02), (0.045, 0.02), (0.045, -0.015), (-0.045, -0.015), (-0.045, 0.02), (-0.075, 0.02)]
        parts.append(rp.slab(web, 0.36 - low, "EnamelMetal", kit.STEEL, edge=0.008, at=(x, b.rail, (0.36 + low) / 2)))
        parts.append(rp.bolt((x, b.rail - 0.043, 0.30), (0, -1, 0), 0.035, 0.03))
    for z in [0.02] + ([low + 0.18] if low < -0.6 else []):
        parts.append(rp.box((0.60, 0.05, 0.13), "EnamelMetal", kit.STEEL, (0, b.rail - 0.02, z), 0.015))
        parts += rp.hazard(0.42, 0.075, (0, b.rail - 0.043, z), (0, -1, 0), stripes=5, thick=0.016)
    if low < -0.6:
        for side in (-1, 1):
            parts.append(rp.rod((side * 0.24, b.rail, low + 0.24), (side * -0.24, b.rail, -0.06), 0.022, "ZincAlloy", None, 10))
    return parts


def ruler(b, side):
    """The bent steel ruler that protects the upper edge, with its scale."""
    z0 = b.top - 0.012
    outline = [(0.075, z0 - 0.02), (0.18, z0 + 0.005), (0.18, z0 + 0.03), (0.075, z0 + 0.012)]
    parts = [b.long(outline, 0.0, b.half + 0.02, "BrushedSteel", edge=0.004, side=side)]
    along, out = b.wing(side)
    count = int(b.half / 0.05)
    up = Vector((0, 0, 1))
    for k in range(2, count):
        size = 0.052 if k % 10 == 0 else 0.038 if k % 5 == 0 else 0.022
        spot = Vector((0, b.y, z0 + 0.0255)) + along * (0.05 * k) + out * (0.174 - size / 2)
        tick = rp.box((0.008, size, 0.006), "Graphite", None, (0, 0, 0), 0)
        parts.append(rp.move(tick, rp.Matrix.Translation(spot) @ rp.frame((0, 0, 0), up - out * 0.24, along)))
    return parts


def blade(b):
    parts = []
    s_end = b.half
    for side in (-1, 1):
        skin = rp.strip(b.line, 0.045, -1.0)
        parts.append(b.long(skin, 0.0, s_end, "EnamelMetal", ORANGE, edge=0.01, side=side))
        # Cutting edge: thick steel segments, each with two countersunk screws.
        edge = [(0.085, b.low + 0.19), (0.118, b.low + 0.0), (0.150, b.low + 0.0), (0.150, b.low + 0.06), (0.085, b.low + 0.215)]
        edge = [(b.reach(b.low + 0.20) - 0.015, b.low + 0.205), (0.095, b.low), (0.135, b.low), (0.150, b.low + 0.03), (b.reach(b.low + 0.20) + 0.028, b.low + 0.205)]
        count = max(3, round((s_end - 0.1) / 0.5))
        step = (s_end - 0.09) / count
        for k in range(count):
            s0 = 0.09 + step * k
            parts.append(b.long(edge, s0 + 0.006, s0 + step - 0.006, "BrushedSteel", edge=0.007, side=side))
            for share in (0.22, 0.78):
                z = b.low + 0.135
                spot = b.at(side * (s0 + step * share), z)
                push = Vector((side * rp.math.sin(b.sweep), rp.math.cos(b.sweep), 0.35)).normalized()
                parts.append(rp.screw(spot + push * 0.036, push, 0.03))
        parts += ruler(b, side)
        # Rivets above the cutting edge and under the ruler.
        for k in range(int((s_end - 0.2) / 0.19) + 1):
            s = side * (0.17 + 0.19 * k)
            for z in (b.low + 0.265, b.top - 0.085):
                n = b.normal(z, side)
                parts.append(rp.rivet(b.at(s, z), n, 0.024, "ZincAlloy", None, 8))
        # Painted arrows that point outwards.
        z = (b.low + b.top) / 2 - 0.02
        tall = min(0.32, (b.top - b.low) * 0.32)
        reach = tall * 0.42
        arrows = int((s_end - 0.30) / 0.42)
        for k in range(arrows):
            s = 0.47 + 0.42 * k
            shape = [(-0.085 - reach / 2, -tall / 2), (0.085 - reach / 2, -tall / 2), (0.085 + reach / 2, 0), (0.085 - reach / 2, tall / 2), (-0.085 - reach / 2, tall / 2), (-0.085 + reach / 2, 0)]
            # Seen from the front the car's right is on the left.
            if side > 0:
                shape = [(-x, y) for x, y in shape[::-1]]
            n = Vector((side * rp.math.sin(b.sweep), rp.math.cos(b.sweep), 0))
            color = BLACK if k % 2 == 0 else CREAM
            parts.append(rp.on_surface(shape, 0.012, "EnamelMetal", color, at=b.at(side * s, z), normal=n))
        # Spikes: turned steel points screwed on hexagon feet.
        spikes = max(2, int((s_end - 0.3) / 0.52))
        for k in range(spikes):
            s = side * (0.45 + (s_end - 0.62) * k / max(1, spikes - 1))
            z = b.top - 0.20 if b.top - b.low < 1.1 else b.top - 0.25
            n = (b.normal(z, side) + Vector((0, 0, 0.12))).normalized()
            spot = b.at(s, z)
            parts.append(rp.lathe([(0, -0.02), (0.082, -0.02), (0.082, 0.035), (0, 0.035)], "ZincAlloy", None, 6, at=spot, z=n))
            parts.append(rp.lathe([(0, 0.02), (0.058, 0.02), (0.056, 0.06), (0.012, 0.27), (0, 0.276)], "Chrome", None, 18, [0, 0, 0.02, 0.006, 0], at=spot, z=n))
        # End plate with a hook, and a marker pole that shows the driver how wide this is.
        end = rp.fillet([(0.16, b.low - 0.005), (0.17, b.low + 0.09), (0.05, b.low + 0.30), (0.04, b.top - 0.22), (0.20, b.top + 0.02), (0.14, b.top + 0.06), (-0.09, b.top - 0.02), (-0.10, b.low + 0.20), (0.02, b.low - 0.005)][::-1], [0.02, 0.05, 0.03, 0.02, 0.02, 0.1, 0.08, 0.03, 0.02], 3)
        parts.append(b.long(end, s_end - 0.01, s_end + 0.035, "EnamelMetal", kit.STEEL, edge=0.01, side=side))
        along, out = b.wing(side)
        foot = Vector((0, b.y, b.top - 0.03)) + along * (s_end - 0.05) - out * 0.03
        parts.append(rp.rod(foot + Vector((0, 0, -0.10)), foot + Vector((0, 0, 0.10)), 0.026, "ZincAlloy", None, 12, 0.006))
        parts.append(rp.rod(foot, foot + Vector((side * 0.05, -0.02, 0.50)), 0.014, "ColorPlastic", CREAM, 8, 0, 0.010))
        parts.append(rp.ball(0.042, "ColorPlastic", ORANGE, foot + Vector((side * 0.052, -0.021, 0.51)), 14, 8))
        # Stiffeners on the back.
        ribs = max(2, round(s_end / 0.55))
        for k in range(ribs):
            s = 0.42 + (s_end - 0.55) * k / max(1, ribs - 1)
            rib = [(y - 0.03, z) for y, z in b.line]
            back = rp.fillet([(-0.15, b.top - 0.16), (-0.15, b.low + 0.36)], 0, 1, False)
            parts.append(b.long([rib[0], *rib[1:], *back], s - 0.02, s + 0.02, "EnamelMetal", ORANGE, edge=0.007, side=side))
        for z in (b.low + 0.42, b.top - 0.22):
            along, out = b.wing(side)
            p0 = Vector((0, b.y, z)) - out * 0.115
            parts.append(rp.rod(p0 + along * 0.02, p0 + along * (s_end - 0.06), 0.035, "EnamelMetal", kit.STEEL, 12, 0.006))
    # The prow in the middle.
    keel = [(y + 0.075, z) for y, z in b.line]
    keel[0] = (0.20, b.low - 0.004)
    keel[-1] = (0.215, b.top + 0.035)
    outline = [*keel, (-0.10, b.top + 0.0), (-0.10, b.low + 0.18), (0.05, b.low - 0.004)]
    outline = rp.fillet(outline, [0.02] + [0] * (len(keel) - 2) + [0.02, 0.06, 0.06, 0.02], 3)
    parts.append(rp.slab(outline, 0.115, "Gunmetal", None, edge=0.02, steps=2, at=(0, b.y, 0), z=(1, 0, 0), x=(0, 1, 0)))
    for z in (b.low + 0.27, (b.low + b.top) / 2 + 0.02, b.top - 0.13):
        for x in (-1, 1):
            parts.append(rp.bolt((x * 0.056, b.y + b.reach(z) + 0.03, z), (x, 0, 0), 0.026, 0.02, washer=False))
    # Shoes that ride on the rails.
    for x in (-RAIL_X, RAIL_X):
        for z in (b.low + 0.42, b.top - 0.22):
            parts.append(rp.box((0.082, 0.04, 0.17), "ZincAlloy", None, (x, b.rail + 0.004, z), 0.012))
            parts.append(rp.rod((x - 0.105, b.rail + 0.005, z), (x + 0.105, b.rail + 0.005, z), 0.022, "Chrome", None, 10, 0.005))
    return parts


def build(name):
    rm.tk.start()
    b = Blade(*VARIANTS[name])
    fixed = rm.part("Base", base(b))
    ram = rm.part("Thrust", thrust(b), fixed, (0, b.rail, 0))
    rm.pose(ram, "Open", move=(0, STROKE, 0))
    rm.part("Blade", blade(b), ram, (0, b.y, 0))
    rm.socket("Muzzle_0", (0, b.y + 0.3, (b.low + b.top) / 2), ram)
    main = name == "ram_plow"
    views = {"front": (-30, 16, 1.0), "chase": (180, 34, 1.0), "side": (90, 8, 1.0)}
    if main:
        views |= {"close": (-24, 12, 2.6, (-0.75, b.y, -0.1)), "back": (150, 24, 1.8, (0, 0.3, 0))}
    rm.finish(f"weapons/{name}", views, act_views={"open": (120, 24, 1.0)} if main else {})


for variant in VARIANTS:
    build(variant)
