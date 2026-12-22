# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Small parts both tanks share: rivets, bolts, tabs, lamps, handles, hinges, letters, welds, cables.

A bit stands on z = 0 of its own axes with +Z out of the surface it is put on. Bits made of one material
return a `Piece`; bits of several materials add themselves to a node at a matrix.
"""

import math

import bpy
import numpy as np
from mathutils import Matrix

import toylib as tk
from tank_geo import (
    TAU, box, circle, cylinder, facing, fillet, frames, from_mesh, join, lathe, loft, matrix, pipe, prism, quads,
    rod, rrect, solid, sweep, torus,
)
from tank_node import MEDIUM, SMALL, TINY

# ---------------------------------------------------------------------------------------------
# Fasteners


def rivet(radius=0.05, height=0.032, sides=9):
    """A domed rivet head. There are hundreds, so it has two rows of faces and no foot."""
    return lathe([(radius, -0.012), (radius * 0.74, height * 0.72), (0, height)], sides, angle=80)


def bolt(radius=0.06, height=0.05, washer=True):
    """A hex head with a chamfer, on a washer."""
    head = lathe([(radius, -0.012), (radius, height * 0.72), (radius * 0.8, height), (0, height)], 6, angle=20)
    if not washer:
        return head
    return join([head, lathe([(radius * 1.35, -0.012), (radius * 1.35, 0.013), (0, 0.013)], 9)])


def screw(radius=0.07, height=0.035):
    """A round head with a slot across it."""
    half = radius * 0.17
    lobes = []
    for turn in (0.0, math.pi):
        a0, a1 = math.asin(half / radius), math.pi - math.asin(half / radius)
        arc = [(radius * math.cos(a), radius * math.sin(a)) for a in np.linspace(a0, a1, 7)]
        lobes.append(prism(arc, -0.012, height, r=0.01, seg=1).moved(Matrix.Rotation(turn, 4, "Z")))
    return join(lobes + [lathe([(radius * 0.95, -0.012), (radius * 0.95, height * 0.3), (0, height * 0.3)], 12)])


def tab(width=0.13, length=0.17, thick=0.026):
    """A tin tab pushed through a slot from behind and bent flat along +Y. Holds the toy together."""
    flat = prism([(x, y + length / 2) for x, y in rrect(width / 2, length / 2, width * 0.32, 2)], -0.01, thick, r=0.009, seg=1)
    bend = rod([(-width / 2 + 0.012, 0, 0.004), (width / 2 - 0.012, 0, 0.004)], thick * 0.95, 6)
    return join([flat, bend])


def slot_mark(width=0.19, height=0.034):
    """The slot a tab comes through."""
    return prism(rrect(width / 2, height / 2, height * 0.4, 2), -0.02, 0.004)


def tabs(node, places, width=0.13, length=0.17):
    """Tabs with their slots."""
    node.many("InteriorDark", slot_mark(width * 1.45), places, TINY)
    node.many("ZincAlloy", tab(width, length), places, SMALL)


# ---------------------------------------------------------------------------------------------
# Letters and emblems


def letters(body, size, height=0.03, bevel=0.006, spacing=1.0, fine=2):
    """Raised letters, centred, readable from +Z with +Y up."""
    curve = bpy.data.curves.new("Letters", "FONT")
    curve.body = body
    curve.size = size
    curve.space_character = spacing
    curve.resolution_u = fine
    curve.extrude = max(height / 2 + 0.01 - bevel, 0.002)
    curve.bevel_depth = bevel
    curve.bevel_resolution = 0
    curve.align_x, curve.align_y = "CENTER", "CENTER"
    obj = tk.to_mesh(_linked("Letters", curve))
    piece = from_mesh(obj.data, angle=35)
    bpy.data.objects.remove(obj)
    return piece.at(0, 0, height / 2 - 0.01)


def _linked(name, data):
    obj = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def star(points, outer, inner, turn=90.0):
    """Outline of a star."""
    out = []
    for i in range(points * 2):
        a = math.radians(turn) + math.pi * i / points
        r = outer if i % 2 == 0 else inner
        out.append((r * math.cos(a), r * math.sin(a)))
    return out


# ---------------------------------------------------------------------------------------------
# Lamps


def lamp(node, m, r, depth, shell="BodyPaint", lens="HeadlightLens", visor=None, sides=40, bulb=0.50):
    """A round headlight: cup, chromed rim, mirror bowl, ribbed lens and a cap in front of the bulb. `m` stands
    on the front rim and looks along +Z. `visor` is the slot of an eyelid over the upper half.

    A lens glows evenly and therefore always looks flat. The depth comes from what is around and in front of
    it: a bowl in steps, of which every ring mirrors something else, and the dark back of the cap."""
    cup = [(0, -depth), (r * 0.45, -depth * 0.97), (r * 0.8, -depth * 0.72), (r * 0.97, -depth * 0.36), (r, -0.05), (r * 0.93, 0.0),
           (r * 0.9, -0.06), (r * 0.5, -depth * 0.55), (0, -depth * 0.6)]
    node.add(shell, lathe(cup, sides, angle=50), m, keep=3)
    node.add("Chrome", torus(r * 0.965, r * 0.085, sides, 8), m)
    glass, bowl = r * bulb, r * 0.44  # deeper bowls show nothing but the lens and turn white

    def wall(at):
        return -bowl * (1 - (at / 0.94) ** 2)

    steps = 4 if r > 0.3 else 3
    ring = (0.94 - bulb * 0.92) / steps
    mirror = [(r * 0.94, -0.012)]
    for k in range(steps):
        outer, inner = 0.94 - k * ring, 0.94 - (k + 1) * ring
        mirror += [(r * (outer - ring * 0.12), wall(outer) - r * 0.045), (r * inner, wall(inner) + r * 0.012)]
    # From the axis out along the back and in again along the front: `lathe` closes open ends with a disc,
    # which would lie across the whole lamp.
    back = [(0, -bowl - r * 0.07), (r * 0.6, -bowl - r * 0.02), (r * 0.9, -r * 0.2), (r * 0.98, -0.03)]
    node.add("Chrome", lathe(back + mirror + [(0, -bowl - r * 0.02)], sides, angle=22), m)
    face = [(1.0, -0.36), (1.0, -0.23), (0.95, -0.19), (0.82, -0.155), (0.79, -0.185), (0.64, -0.12), (0.61, -0.15), (0.45, -0.095), (0.42, -0.12), (0.0, -0.08)]
    node.add(lens, lathe([(glass * x, r * z) for x, z in face], sides - 4, angle=28), m)
    node.add("Chrome", torus(glass * 1.03, r * 0.035, sides - 4, 6), m @ matrix((0, 0, -r * 0.25)), SMALL)
    cap = [(0, -0.16), (0.15, -0.16), (0.185, -0.075), (0.175, -0.045), (0.10, -0.005), (0, 0.01)]
    node.add("Chrome", lathe([(r * x, r * z) for x, z in cap], 20, angle=40), m, SMALL)
    if visor:
        lid = []
        for k in range(25):
            a = math.pi * k / 24
            reach = r * 0.62 * math.sin(a) ** 1.3
            lid.append([(r * s * math.cos(a), r * s * math.sin(a), z) for s, z in (
                (1.03, -r * 0.35), (1.09, -r * 0.35), (1.10, reach - 0.03), (1.075, reach), (1.045, reach), (1.03, reach - 0.03))])
        node.add(visor, loft(lid, angle=50), m, MEDIUM)


def marker(node, m, r, height, lens="TaillightLens", base="Chrome"):
    """A small round light: a bull's eye in a metal ring, with a groove that keeps it from looking flat."""
    node.add(base, lathe([(r * 1.32, -0.03), (r * 1.32, height * 0.22), (r * 1.2, height * 0.42), (r * 1.02, height * 0.42), (r * 0.98, -0.03)], 28, loop=True), m, SMALL)
    eye = [(1.0, -0.2), (1.0, 0.30), (0.93, 0.50), (0.80, 0.60), (0.71, 0.58), (0.68, 0.22), (0.61, 0.22), (0.57, 0.66), (0.44, 0.86), (0.24, 0.97), (0, 1.0)]
    node.add(lens, lathe([(r * x, height * z) for x, z in eye], 28, angle=35), m)


# Warnings, arrows and lettering that have to stay readable where a racing stripe in the accent colour of the
# paint job runs underneath. `TrimPaint` would vanish there.
INK = "ColorPlastic#14161a"


# ---------------------------------------------------------------------------------------------
# Handles, hinges, springs


def handle(width, height, radius=0.028, sides=8):
    """A bent wire handle lying along X, with flattened feet."""
    path = fillet([(-width / 2, 0, -0.03), (-width / 2, 0, height), (width / 2, 0, height), (width / 2, 0, -0.03)], height * 0.6, 4)
    feet = [cylinder(radius * 2.0, 0.03, 12, 0.008, 1).at(x, 0, 0.008) for x in (-width / 2, width / 2)]
    return join([rod(path, radius, sides)] + feet)


def hinge(width, radius=0.035, leaf=0.12, knuckles=3):
    """A hinge along X: a pin in knuckles, and two leaves along Y."""
    parts = []
    step = width / knuckles
    for k in range(knuckles):
        parts.append(cylinder(radius, step * 0.92, 12, 0.006, 1).moved(matrix((-width / 2 + step * (k + 0.5), 0, radius * 0.6), (0, 90, 0))))
    for side in (-1, 1):
        parts.append(box(width, leaf, 0.026, 0.008, 1).at(0, side * (leaf / 2 + radius * 0.5), 0.006))
    parts.append(cylinder(radius * 0.55, width * 1.06, 8).moved(matrix((0, 0, radius * 0.6), (0, 90, 0))))
    return join(parts)


def coil(radius, wire, length, turns, sides=8, per_turn=16, taper=1.0):
    """A spring along Z from 0 to `length`, with its ends ground flat enough to sit on something."""
    count = int(turns * per_turn)
    path = []
    for k in range(count + 1):
        t = k / count
        a = TAU * turns * t
        rise = wire + (length - 2 * wire) * min(max((t * turns - 0.6) / (turns - 1.2), 0), 1)
        r = radius * (1 + (taper - 1) * t)
        path.append((r * math.cos(a), r * math.sin(a), rise))
    return rod(path, wire, sides)


def gear(teeth, outer, root, thick, bore=0.05, spokes=0, hub=0.0):
    """A gear wheel around Z, centred, with a bore, optional cut-outs between spokes and a hub."""
    outline = []
    for i in range(teeth):
        a, step = TAU * i / teeth, TAU / teeth
        for share, r in ((-0.29, root), (-0.13, outer), (0.13, outer), (0.29, root)):
            outline.append((r * math.cos(a + share * step), r * math.sin(a + share * step)))
    from tank_surf import panel, plane

    holes = [circle(bore, 14)]
    if spokes:
        rim, inner = root - 0.09, max(hub, bore) + 0.07
        for k in range(spokes):
            a0 = TAU * k / spokes + 0.045 / inner
            a1 = TAU * (k + 1) / spokes - 0.045 / inner
            b0, b1 = TAU * k / spokes + 0.045 / rim, TAU * (k + 1) / spokes - 0.045 / rim
            arc = [(rim * math.cos(b), rim * math.sin(b)) for b in np.linspace(b0, b1, 5)]
            back = [(inner * math.cos(b), inner * math.sin(b)) for b in np.linspace(a1, a0, 3)]
            holes.append(arc + back)
    parts = [piece for _, piece in panel(plane((0, 0, thick / 2), (1, 0, 0), (0, 1, 0)), outline, thick, 0.008, holes, steps=1)]
    if hub:
        parts.append(pipe(hub, bore, thick * 2.0, 18, 0.01))
    return join(parts)


# ---------------------------------------------------------------------------------------------
# Welds, cables, chains


def weld(points, radius=0.035, seed=0, closed=False, pitch=0.045, up=(0, 0, 1), flat=False):
    """A weld bead along a path: a row of overlapping scales, a little uneven as from a steady hand. `flat`
    saves the lower half, for beads that lie in a groove."""
    from tank_loops import refine

    path = np.asarray(points, dtype=float)
    if closed:
        path = np.concatenate((path, path[:1]))
    path = refine(path, pitch / 2)
    if closed:
        path = path[:-1]
    rng = np.random.default_rng(seed)
    count = len(path)
    wave = np.where(np.arange(count) % 2 == 0, 1.0, 0.8)
    scale = wave * (1 + 0.10 * np.interp(np.arange(count), np.arange(0, count + 8, 8), rng.uniform(-1, 1, len(np.arange(0, count + 8, 8)))))
    section = circle(radius, 7)
    if flat:
        section = [(radius * math.cos(a), radius * math.sin(a)) for a in np.radians((-35, 25, 90, 155, 215))]
    return sweep(path, section, closed=closed, scale=scale, up=up, angle=80)


def rope(points, radius, strands=5, lay=0.55, closed=False):
    """A twisted steel cable: lobes that wind around the path, one turn in `lay` centimetres."""
    from tank_loops import refine

    path = refine(np.asarray(points, dtype=float), lay / 6)
    length = np.linalg.norm(np.diff(path, axis=0), axis=1).sum()
    section = []
    for k in range(strands * 3):
        a, r = TAU * k / (strands * 3), radius * (1.0 if k % 3 else 0.76)
        section.append((r * math.cos(a), r * math.sin(a)))
    turns = round(length / lay)
    return sweep(path, section, closed=closed, twist=360.0 * turns, angle=75)


# Pennants fly half outward: straight back they would show the chase camera nothing but their edge.
WIND = math.radians(52)


def waving(foot, along, wave, z):
    """Points of a pennant on a pole at `foot`: `along` the wind, and `wave` across it. A surface made of them needs
    `flip` on the left side of the car, so that its print looks back."""
    reach, side = along + 0.016, math.copysign(1, foot[0])
    x = foot[0] + side * reach * math.sin(WIND) + wave * math.cos(WIND)
    y = foot[1] - reach * math.cos(WIND) + side * wave * math.sin(WIND)
    return np.stack((x, y, z), axis=1)


def eye_end(m, radius=0.1, wire=0.03):
    """The loop at the end of a cable with its thimble and clamp, along +Y."""
    loop = torus(radius, wire, 20, 7).at(0, radius + 0.1, 0)
    sleeve = cylinder(wire * 1.7, 0.2, 10, 0.01, 1).moved(matrix((0, 0.0, 0), (90, 0, 0)))
    return join([loop, sleeve]).moved(m)


def shackle(m, size=0.14, wire=0.036):
    """A tow shackle: a bow with a pin, hanging along -Y."""
    arc = [(size * 0.62 * math.cos(a), -size * 0.55 + size * 0.62 * math.sin(a), 0) for a in np.linspace(0.35, -math.pi - 0.35, 13)]
    path = [(size * 0.42, size * 0.5, 0)] + arc + [(-size * 0.42, size * 0.5, 0)]
    pin = cylinder(wire * 1.05, size * 1.5, 10, 0.008, 1).moved(matrix((0, size * 0.45, 0), (0, 90, 0)))
    ends = [cylinder(wire * 1.9, wire * 1.8, 12, 0.01, 1).moved(matrix((x, size * 0.45, 0), (0, 90, 0))) for x in (-size * 0.44, size * 0.44)]
    return join([rod(path, wire, 8), pin] + ends).moved(m)


# ---------------------------------------------------------------------------------------------
# Shapes made of a side view


def slab(outline, x0, x1, r=0.03, seg=2):
    """A side view (counter-clockwise y, z points seen from +X) given thickness from x0 to x1."""
    turn = Matrix(((0, 0, 1, 0), (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
    return prism(outline, x0, x1, r=r, seg=seg).moved(turn)


def belt_outline(centers, steps=8):
    """The outline of a rubber band around circles (y, z, radius) lying in convex order, counter-clockwise."""
    out = []
    count = len(centers)
    for i in range(count):
        (px, py, pr), (x, y, r), (nx, ny, nr) = centers[i - 1], centers[i], centers[(i + 1) % count]

        def leave(ax, ay, ar, bx, by, br):
            """Direction in which the band lifts off circle a on its way to circle b."""
            share = (ar - br) / math.hypot(bx - ax, by - ay)
            return math.atan2(by - ay, bx - ax) - math.acos(max(-1.0, min(1.0, share)))

        a0, a1 = leave(px, py, pr, x, y, r), leave(x, y, r, nx, ny, nr)
        while a1 < a0:
            a1 += TAU
        for k in range(steps + 1):
            a = a0 + (a1 - a0) * k / steps
            out.append((x + r * math.cos(a), y + r * math.sin(a)))
    return out


__all__ = [
    "belt_outline", "bolt", "coil", "eye_end", "frames", "gear", "handle", "hinge", "lamp", "letters", "marker", "quads",
    "rivet", "rope", "screw", "shackle", "slab", "slot_mark", "solid", "star", "tab", "tabs", "weld", "facing",
]
