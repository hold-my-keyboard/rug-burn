# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Building blocks for the main weapons and projectiles.

Everything is placed in *weapon space*: Blender axes, centimetres at scale 1, origin at the mounting
face, +Y forward, +Z up.

A part is a function `make(m)` that puts closed shapes (turned, boxed, extruded, swept) into a `Mesh`.
It runs once per level of detail. The `Mesh` knows its level and builds the same shapes with fewer
corners, without roundings and finally without screws, so a coarse level is still a clean model and
not a crumpled one. `wrig.node` calls it and makes the objects.
"""

import contextlib
import math

from mathutils import Matrix, Vector

import toylib as tk
from wshapes import (  # noqa: F401  outlines are used through this module
    TAU, arc, around, circle, direction, gear_outline, holed, hull, inset, lathe_shape, placed, plate_shape,
    prism_shape, rect, rounded, saw_outline, sector, signed_area, smooth_path, sweep_shape, text_shape,
    thin_out, turn_to,
)

LEVELS = 4
# Turns for outlines drawn as seen from the side (x forward, y up, depth across the gun) and from
# behind (x right, y up, depth towards the viewer).
SIDE, BACK = (90, 0, 90), (90, 0, 0)
# How far the surface of each level may be off, in weapon units. The game picks levels by
# `asset_gen::simplify::max_error`; these keep that promise for parts of one to three units.
ERROR = (0.0, 0.005, 0.016, 0.042)

# Preview looks for slots `toylib` does not know. Only for the studio renders.
tk.PREVIEW.update({
    "PaperSheet": ((0.92, 0.89, 0.8), 0.0, 0.85, {}),
    "Eraser": ((0.8, 0.3, 0.32), 0.0, 0.85, {}),
    "Graphite": ((0.05, 0.05, 0.055), 0.3, 0.45, {}),
    "PencilPaint": ((0.87, 0.45, 0.01), 0.0, 0.35, {"coat": 0.6}),
    "GlowPlastic": ((0.5, 0.93, 0.4), 0.0, 0.5, {"glow": 0.8}),
})


class Mesh:
    """Shapes in weapon space that become one object, one material slot per surface."""

    def __init__(self, level=0):
        self.level = level
        self.error = ERROR[level]
        self.points, self.faces, self.uvs, self.face_slots = [], [], [], []
        # Faces with the same number (0 and up) are one round band: no crisp edges between them.
        self.bands = []
        self.slots = []
        self._place = [Matrix.Identity(4)]

    @contextlib.contextmanager
    def at(self, pos=(0, 0, 0), rot=(0, 0, 0), scale=1.0, axis=None):
        """Everything made inside is placed relative to this position and turn. With `axis`, Z points
        along it."""
        step = placed(pos, rot, scale)
        self._place.append(self._place[-1] @ (step @ turn_to(axis) if axis else step))
        try:
            yield self
        finally:
            self._place.pop()

    def both_sides(self, make):
        """Calls `make()` twice, the second time mirrored across the middle plane (x = 0)."""
        make()
        with self.at(scale=(-1, 1, 1)):
            make()

    def add(self, slot, shape, matrix=None, around=0):
        """Puts a finished shape in place. `slot` is a SurfaceKind name, optionally with #rrggbb.
        `around` is the number of faces per band of a round shape; it is shaded round across them."""
        points, faces, uvs = shape
        matrix = self._place[-1] @ matrix if matrix else self._place[-1]
        det = matrix.determinant()
        size = abs(det) ** (1 / 3)
        if slot not in self.slots:
            self.slots.append(slot)
        index, start, first = self.slots.index(slot), len(self.points), len(self.faces)
        self.points += [matrix @ Vector(p) for p in points]
        self.bands += [first + i // around if around else -1 for i in range(len(faces))]
        for face, uv in zip(faces, uvs):
            corners = [start + v for v in face]
            uv = [(u * size, v * size) for u, v in uv]
            if det < 0:
                corners.reverse()
                uv.reverse()
            self.faces.append(corners)
            self.uvs.append(uv)
            self.face_slots.append(index)

    def _gone(self, *dims):
        """Whether a shape with these measurements is too small for this level."""
        dims = sorted(dims)
        return self.level > 0 and (dims[-1] < 2.4 * self.error or dims[-2] < 1.1 * self.error)

    def _sides(self, sides, radius):
        """As many corners as a circle needs to stay within the allowed error."""
        if self.level == 0:
            return sides
        least = (0, 6, 5, 4)[self.level]
        if radius <= self.error * 1.05:
            return min(sides, least)
        need = math.ceil(math.pi / math.acos(1 - self.error / radius))
        # Only a few different numbers, so that rings around one axis get matching corners and a
        # painted band does not sink into the tin below it.
        need = next((n for n in (4, 5, 6, 8, 10, 12, 16, 20, 24, 32) if n >= need), 48)
        return max(least, min(sides, need)) if sides > least else sides

    # -- shapes

    def lathe(self, slot, profile, at=(0, 0, 0), axis="Z", sides=32, round=0.0, steps=2, phase=0.0, band=False):
        """A turned shape. `profile` lists (radius, position along the axis) so that the material is on
        the left when the radius points right and the axis up. Ends away from the axis are closed
        with a flat cap. If the last point equals the first it is a ring (a pipe section). A third
        number on a point is its own rounding. `band` marks paint or tape around something else:
        coarse levels lift it a little, or it would vanish in the simplified thing below."""
        loop = len(profile) > 2 and tuple(profile[0][:2]) == tuple(profile[-1][:2])
        pts = list(profile[:-1] if loop else profile)
        if not loop:
            pts = ([(0.0, pts[0][1])] if pts[0][0] > 1e-6 else []) + pts
            pts += [(0.0, pts[-1][1])] if pts[-1][0] > 1e-6 else []
        widest = max(p[0] for p in pts)
        length = max(p[1] for p in pts) - min(p[1] for p in pts)
        if self._gone(2 * widest, 2 * widest, length):
            return
        if self.level == 0:
            pts = rounded(pts, round, steps, loop)
        else:
            pts = [p[:2] for p in pts]
            if loop and widest - min(p[0] for p in pts) < 1.6 * self.error:
                # The bore of a thin tube is no longer visible: a solid bar will do.
                ends = min(p[1] for p in pts), max(p[1] for p in pts)
                pts, loop = [(0.0, ends[0]), (widest, ends[0]), (widest, ends[1]), (0.0, ends[1])], False
            if band:
                pts = [(r + self.error if r > 0 else r, z) for r, z in pts]
                widest += self.error
            # A thin rod must not collapse onto its own axis.
            keep = thin_out(pts, min(self.error, 0.4 * widest), loop)
            if len(keep) > 2:
                pts = [pts[i] for i in keep]
            elif max(widest - min(p[0] for p in pts), length) < 2 * self.error:
                return
            # Else it is a broad ring of paint: too thin to have a shape, but its colour is seen.
        faceted = sides <= 8
        sides = self._sides(sides, widest)
        shape = lathe_shape(tuple((p[0], p[1]) for p in pts), sides, loop, phase)
        self.add(slot, shape, Matrix.Translation(Vector(at)) @ turn_to(axis), 0 if faceted else sides)

    def rod(self, slot, radius, start, end, sides=16, round=0.0, radius2=None):
        """A round bar or cone between two points."""
        a, b = Vector(start), Vector(end)
        top = radius if radius2 is None else radius2
        self.lathe(slot, [(radius, 0), (top, (b - a).length)], at=a, axis=b - a, sides=sides, round=round, steps=1)

    def pipe(self, slot, outer, inner, start, end, sides=24, round=0.0):
        """A tube with a real bore between two points."""
        a, b = Vector(start), Vector(end)
        n = (b - a).length
        ring = [(inner, 0), (outer, 0), (outer, n), (inner, n), (inner, 0)]
        self.lathe(slot, ring, at=a, axis=b - a, sides=sides, round=round, steps=1)

    def ball(self, slot, radius, at=(0, 0, 0), sides=16, scale=(1, 1, 1)):
        """A ball, or an egg with a `scale` per axis."""
        rings = max(3, self._sides(sides, radius) // 2)
        profile = [(radius * math.cos(a), radius * math.sin(a))
                   for a in (math.pi * (k / rings - 0.5) for k in range(rings + 1))]
        profile[0], profile[-1] = (0.0, -radius), (0.0, radius)
        if self._gone(*(2 * radius * s for s in scale)):
            return
        sides = self._sides(sides, radius)
        self.add(slot, lathe_shape(tuple(profile), sides, False, 0.0), placed(at, scale=scale), sides * rings)

    def box(self, slot, size, at=(0, 0, 0), rot=(0, 0, 0), bevel=0.02, steps=2):
        """A box with all edges rounded."""
        if self._gone(*size):
            return
        x, y, z = size
        bevel = min(bevel, 0.45 * min(size))
        if self.level > 0:
            steps = 1
            bevel = 0.0 if bevel < 2.5 * self.error else bevel
        outline = rounded(rect(x, y), bevel, steps) if bevel > 0 else rect(x, y)
        self.add(slot, prism_shape(tuple(outline), z, bevel, steps), placed(at, rot))

    def prism(self, slot, outline, depth, at=(0, 0, 0), rot=(0, 0, 0), bevel=0.0, steps=1, axis=None):
        """An outline in the local XY plane, extruded `depth` along Z (centred)."""
        outline = [tuple(p[:2]) for p in outline]
        outline = outline if signed_area(outline) > 0 else outline[::-1]
        xs, ys = [p[0] for p in outline], [p[1] for p in outline]
        if self._gone(max(xs) - min(xs), max(ys) - min(ys), depth):
            return
        if self.level > 0:
            outline = [outline[i] for i in thin_out(outline, self.error, True)]
            bevel, steps = (0.0 if bevel < 2.5 * self.error else bevel), 1
            if len(outline) < 3:
                return
        turn = placed(at, rot) @ turn_to(axis) if axis else placed(at, rot)
        self.add(slot, prism_shape(tuple(outline), depth, min(bevel, depth * 0.45), steps), turn)

    def plate(self, slot, outer, inner, depth, at=(0, 0, 0), rot=(0, 0, 0), bevel=0.0, axis=None, crisp_hole=False):
        """A flat plate with one hole. The two outlines must have the same number of points.
        `crisp_hole` saves the rounding of a hole that nobody sees."""
        if signed_area(outer) < 0:
            outer, inner = outer[::-1], inner[::-1]
        if self._gone(max(p[0] for p in outer) - min(p[0] for p in outer),
                      max(p[1] for p in outer) - min(p[1] for p in outer), depth):
            return
        if self.level > 0:
            keep = sorted(set(thin_out(outer, self.error, True)) | set(thin_out(inner, self.error, True)))
            outer, inner = [outer[i] for i in keep], [inner[i] for i in keep]
            bevel = 0.0
        turn = placed(at, rot) @ turn_to(axis) if axis else placed(at, rot)
        shape = plate_shape(tuple(outer), tuple(inner), depth, min(bevel, depth * 0.45), crisp_hole)
        self.add(slot, shape, turn)

    def gear(self, slot, teeth, r_root, r_tip, depth, at=(0, 0, 0), axis="Z", hole=0.0, fill=0.5, bevel=0.0,
             phase=0.0):
        """A toothed wheel or a knurled knob, centred on `at`. Becomes a plain disc far away."""
        if r_tip - r_root < 1.6 * self.error:
            r, h = (r_root + r_tip) / 2, depth / 2
            ring = [(hole, -h), (r, -h), (r, h), (hole, h), (hole, -h)] if hole else [(r, -h), (r, h)]
            self.lathe(slot, ring, at=at, axis=axis, sides=32)
            return
        outline = gear_outline(teeth, r_root, r_tip, fill, phase=phase)
        if hole:
            inner = [(hole * x / math.hypot(x, y), hole * y / math.hypot(x, y)) for x, y in outline]
            self.plate(slot, outline, inner, depth, at=at, axis=axis, bevel=bevel, crisp_hole=True)
        else:
            self.prism(slot, outline, depth, at=at, axis=axis, bevel=bevel)

    def band(self, slot, outline, thickness, width, at=(0, 0, 0), rot=(0, 0, 0)):
        """A belt around a closed outline in the local XY plane, `width` along Z."""
        outline = outline if signed_area(outline) > 0 else outline[::-1]
        self.plate(slot, outline, inset(outline, thickness), width, at=at, rot=rot)

    def sweep(self, slot, points, radius, sides=8, closed=False, smooth=0):
        """A round bar, cable or hose along a path. `radius` may be a function of 0..1 along it."""
        path = smooth_path(points, smooth, closed) if smooth else [Vector(p) for p in points]
        last = max(1, len(path) - 1)
        radii = [radius(i / last) if callable(radius) else radius for i in range(len(path))]
        if self.level > 0:
            if 2 * max(radii) < 1.1 * self.error:
                return
            keep = thin_out(path, self.error, closed)
            path, radii = [path[i] for i in keep], [radii[i] for i in keep]
        sides = self._sides(sides, max(radii))
        runs = len(path) if closed else len(path) - 1
        self.add(slot, sweep_shape(path, radii, sides, closed), around=sides * runs)

    def spring(self, slot, radius, wire, start, end, turns, per_turn=14, sides=6):
        """A coil spring between two points. A plain tube far away."""
        a, b = Vector(start), Vector(end)
        if self.level >= 2:
            self.rod(slot, radius, a, b, sides=12)
            return
        per_turn = per_turn if self.level == 0 else 8
        count = max(6, int(turns * per_turn))
        turn = turn_to(b - a)
        path = []
        for i in range(count + 1):
            t = i / count
            ring = Vector((radius * math.cos(TAU * turns * t), radius * math.sin(TAU * turns * t), 0))
            path.append(a.lerp(b, t) + turn @ ring)
        sides = sides if self.level == 0 else 4
        self.add(slot, sweep_shape(path, [wire] * len(path), sides, False), around=sides * (len(path) - 1))

    def winding(self, slot, radius, wire, turns, at, axis="Y", sides=28):
        """Wire wound tightly on a spool: one turned shape with a bump per turn, centred on `at`."""
        width = 2 * wire * turns
        steps = 3 if self.level == 0 else 2
        profile = [(radius - wire * 1.5, -width / 2)]
        for k in range(turns):
            for s in range(steps + 1 if k == turns - 1 else steps):
                a = math.pi * s / steps
                profile.append((radius + wire * math.sin(a), -width / 2 + wire * (2 * k + 1 - math.cos(a))))
        profile.append((radius - wire * 1.5, width / 2))
        self.lathe(slot, profile, at=at, axis=axis, sides=sides)

    def text(self, slot, body, size, depth, at=(0, 0, 0), rot=(0, 0, 0), wrap=0.0):
        """Raised letters. They lie in the XY plane reading along +X; `wrap` bends them around a
        cylinder of that radius whose axis is Y, with the letters on its +Z side."""
        if self.level > 2 or (self.level > 0 and size < 9 * self.error):
            return
        points, faces, uvs = text_shape(body, size, depth, (5, 2, 1)[self.level])
        if wrap:
            wrap += self.error
            points = [((wrap + z) * math.sin(x / wrap), y, (wrap + z) * math.cos(x / wrap)) for x, y, z in points]
        self.add(slot, (points, faces, uvs), placed(at, rot))

    # -- fasteners

    def bolt(self, slot, at, axis="Z", radius=0.035, height=0.025):
        """A hexagonal bolt head lying on a surface; `axis` is where it points."""
        if self.level >= 2:
            return
        r, h = radius, height
        profile = [(r, -h), (r, h * 0.7), (r * 0.82, h)] if self.level == 0 else [(r, -h), (r, h)]
        self.add(slot, lathe_shape(((0.0, -h), *profile, (0.0, h)), 6, False, 0.0),
                 Matrix.Translation(Vector(at)) @ turn_to(axis))

    def rivet(self, slot, at, axis="Z", radius=0.03, height=0.02):
        """A domed rivet."""
        if self.level >= 2:
            return
        r, h = radius, height
        profile = ((0.0, -h), (r, -h), (r, h * 0.25), (r * 0.66, h * 0.86), (0.0, h))
        if self.level == 1:
            profile = ((0.0, -h), (r, -h), (r * 0.7, h), (0.0, h))
        sides = 10 if self.level == 0 else 6
        self.add(slot, lathe_shape(profile, sides, False, 0.0),
                 Matrix.Translation(Vector(at)) @ turn_to(axis), sides)

    def screw(self, slot, at, axis="Z", radius=0.035, height=0.02, turn=0.0):
        """A round screw head with a cross slot."""
        if self.level >= 2:
            return
        self.rivet(slot, at, axis, radius, height)
        if self.level == 0:
            with self.at(at):
                with self.at(axis=axis):
                    for k in (0, 90):
                        self.box("InteriorDark", (radius * 1.15, radius * 0.24, height * 0.5),
                                 at=(0, 0, height * 0.82), rot=(0, 0, turn + k), bevel=0.0)

    def ring_of(self, make, center, axis, radius, count, phase=0.0):
        """Calls `make(position)` around a circle: bolts on a flange."""
        for position, _ in around(center, radius, count, axis, phase):
            make(position)
