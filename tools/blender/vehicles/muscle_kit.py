# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Small parts for the muscle shells: rounded boxes, turned parts, pipes, plates, bolts, springs, letters.

A `Piece` is points and faces, nothing in Blender yet, so hundreds of bolts cost nothing. A `Group` collects
pieces with their material and becomes one mesh. Shapes stand on z = 0 or are centred, as noted; axis Z.
"""

import math

import bpy
import numpy as np
from mathutils import Euler, Vector

import muscle_mesh as mm
import toylib as tk

TAU = math.tau
ROUNDNESS = 50  # sides of a circle with radius 1; the error at the outline then stays below 0.002


class Piece:
    def __init__(self, points, faces):
        self.v = np.asarray(points, float).reshape(-1, 3)
        self.f = [tuple(int(i) for i in f) for f in faces]

    def at(self, x, y, z):
        return Piece(self.v + np.array([x, y, z], float), self.f)

    def turned(self, x=0, y=0, z=0):
        """Rotated around the origin by degrees, first x, then y, then z."""
        m = np.array(Euler((math.radians(x), math.radians(y), math.radians(z))).to_matrix())
        return Piece(self.v @ m.T, self.f)

    def scaled(self, x, y=None, z=None):
        s = np.array([x, x if y is None else y, x if z is None else z], float)
        faces = self.f if s.prod() > 0 else [f[::-1] for f in self.f]
        return Piece(self.v * s, faces)

    def mirrored(self):
        return self.scaled(-1, 1, 1)

    def facing(self, direction, up=(0, 0, 1)):
        """Turned so that +Z points along `direction` and +Y as far as possible along `up`."""
        z = np.asarray(direction, float) / np.linalg.norm(direction)
        x = np.cross(up, z)
        if np.linalg.norm(x) < 1e-6:
            x = np.cross((0, 1, 0), z)
        x = x / np.linalg.norm(x)
        y = np.cross(z, x)
        return Piece(self.v @ np.stack([x, y, z]), self.f)

    def __add__(self, other):
        n = len(self.v)
        return Piece(np.concatenate([self.v, other.v]), self.f + [tuple(i + n for i in f) for f in other.f])


def together(pieces):
    out, faces, n = [], [], 0
    for p in pieces:
        out.append(p.v)
        faces += [tuple(i + n for i in f) for f in p.f]
        n += len(p.v)
    return Piece(np.concatenate(out), faces)


class Group:
    """Pieces with materials. `rank` says how early a piece may vanish with distance: 0 stays, 1 goes at
    the third level of detail, 2 at the second."""

    def __init__(self):
        self.items = []

    def add(self, piece, slot, color=None, rank=0, both=False):
        """`both` adds the mirror image on the other side as well."""
        self.items.append((piece, (slot, color), rank))
        if both:
            self.items.append((piece.mirrored(), (slot, color), rank))

    def extend(self, other):
        self.items += other.items

    def moved(self, x, y, z):
        out = Group()
        out.items = [(p.at(x, y, z), s, r) for p, s, r in self.items]
        return out

    def mirrored(self):
        out = Group()
        out.items = [(p.mirrored(), s, r) for p, s, r in self.items]
        return out

    def build(self, name, level=0):
        """One mesh object with everything that is still there at a level of detail, or None."""
        items = [i for i in self.items if i[2] + level <= 2 or i[2] == 0]
        if not items:
            return None
        slots, points, faces, index, n = [], [], [], [], 0
        for piece, slot, _ in items:
            if slot not in slots:
                slots.append(slot)
            points.append(piece.v)
            faces += [tuple(i + n for i in f) for f in piece.f]
            index += [slots.index(slot)] * len(piece.f)
            n += len(piece.v)
        return mm.mesh_object(name, np.concatenate(points), faces, slots, index)


# ---------------------------------------------------------------------------------------------
# Shapes


def rbox(x, y, z, r=0.03, seg=0):
    """A centred box with rounded edges. With `seg` 0 they are single chamfers, which the area-weighted normals
    shade round; higher numbers are for boxes seen from close by."""
    half = np.array([x, y, z], float) / 2
    r = min(r, half.min() * 0.98)
    inner = half - r
    if not seg:
        return _chamfered(half, inner)
    steps = [math.tan(math.pi / 4 * k / seg) for k in range(1, seg + 1)]
    lines = []
    for a in range(3):
        side = [inner[a]] + [inner[a] + r * s for s in steps]
        lines.append(np.array([-v for v in reversed(side)] + side))
    n = 2 * (seg + 1)
    index, points, faces = {}, [], []

    def vertex(i, j, k):
        key = (i, j, k)
        if key not in index:
            p = np.array([lines[0][i], lines[1][j], lines[2][k]])
            q = np.clip(p, -inner, inner)
            d = p - q
            index[key] = len(points)
            points.append(q + r * d / max(np.linalg.norm(d), 1e-12))
        return index[key]

    for a in range(3):
        b, c = (a + 1) % 3, (a + 2) % 3
        for end in (0, n - 1):
            for i in range(n - 1):
                for j in range(n - 1):
                    ring = []
                    for di, dj in ((0, 0), (1, 0), (1, 1), (0, 1)):
                        key = [0, 0, 0]
                        key[a], key[b], key[c] = end, i + di, j + dj
                        ring.append(vertex(*key))
                    faces.append(tuple(ring if end else ring[::-1]))
    return Piece(points, faces)


def _chamfered(half, inner):
    """A box with one flat strip along every edge: 44 triangles."""
    signs = [np.array([sx, sy, sz]) for sz in (-1, 1) for sy in (-1, 1) for sx in (-1, 1)]
    points, index = [], {}
    for s in signs:
        for a in range(3):
            p = inner * s
            p[a] = half[a] * s[a]
            index[(*s, a)] = len(points)
            points.append(p)
    faces = [tuple(index[(*s, a)] for a in range(3)) for s in signs]
    for a in range(3):
        b, c = (a + 1) % 3, (a + 2) % 3
        for u in (-1, 1):
            corners = []
            for v, w in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                s = [0, 0, 0]
                s[a], s[b], s[c] = u, v, w
                corners.append(tuple(s))
            faces.append(tuple(index[(*s, a)] for s in corners))
            # The strip between the faces of axis b and axis c, running along a.
            for v in (-1, 1):
                s, t = [0, 0, 0], [0, 0, 0]
                s[a], s[b], s[c] = -1, u, v
                t[a], t[b], t[c] = 1, u, v
                s, t = tuple(s), tuple(t)
                faces.append((index[(*s, b)], index[(*t, b)], index[(*t, c)], index[(*s, c)]))
    points = np.array(points)
    middle = [points[list(f)].mean(0) for f in faces]
    out = []
    for f, m in zip(faces, middle):
        n = np.cross(points[f[1]] - points[f[0]], points[f[2]] - points[f[0]])
        out.append(f if n @ m > 0 else f[::-1])
    return Piece(points, out)


def block(x, y, z):
    """A plain centred box, for things too small to round."""
    h = np.array([x, y, z], float) / 2
    p = np.array([[sx, sy, sz] for sz in (-1, 1) for sy in (-1, 1) for sx in (-1, 1)]) * h
    return Piece(p, [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)])


def lathe(profile, sides=32, fine=False):
    """Turns [(radius, z), ...], listed from the bottom up along the outside, around Z. Small things get fewer
    sides than asked for, more would not show; `fine` keeps the number, for lamps and other eye-catchers."""
    if not fine:
        sides = min(sides, max(6, math.ceil(ROUNDNESS * math.sqrt(max(r for r, _ in profile)))))
    points, rings, faces = [], [], []
    for r, z in profile:
        if r < 1e-6:
            rings.append([len(points)] * sides)
            points.append((0, 0, z))
        else:
            rings.append([len(points) + i for i in range(sides)])
            points += [(r * math.cos(TAU * i / sides), r * math.sin(TAU * i / sides), z) for i in range(sides)]
    for a, b in zip(rings, rings[1:]):
        for i in range(sides):
            j = (i + 1) % sides
            ring = []
            for v in (a[i], a[j], b[j], b[i]):
                if v not in ring:
                    ring.append(v)
            if len(ring) > 2:
                faces.append(tuple(ring))
    return Piece(points, faces)


def can(radius, height, r=0.02, sides=24, radius2=None):
    """A solid cylinder or cone on z = 0, its upper rim chamfered."""
    top = radius if radius2 is None else radius2
    r = min(r, height * 0.45, max(top, 0.01) * 0.9)
    return lathe([(0, 0), (radius, 0), (top, height - r), (top - r, height), (0, height)], sides)


def pipe_ring(outer, inner, height, r=0.012, sides=32, fine=False):
    """A tube on z = 0 with walls: bezels, washers, clamps. Its upper rims are chamfered. `fine` as in `lathe`."""
    r = min(r, (outer - inner) * 0.45, height * 0.45)
    return lathe([
        (inner, height - r), (inner, 0), (outer, 0), (outer, height - r), (outer - r, height), (inner + r, height),
        (inner, height - r),
    ], sides, fine)


def dome(radius, height, sides=16, rings=3):
    """A cap on z = 0, open below: rivets, lenses, knobs."""
    profile = [(radius, 0)]
    for k in range(1, rings + 1):
        a = math.pi / 2 * k / rings
        profile.append((radius * math.cos(a), height * math.sin(a)))
    profile[-1] = (0, height)
    return lathe(profile, sides)


def ball(radius, sides=16, rings=8):
    return lathe([(radius * math.sin(math.pi * k / rings), -radius * math.cos(math.pi * k / rings)) for k in range(rings + 1)], sides)


def donut(radius, wire, sides=32, wire_sides=10):
    """A ring of round wire, centred."""
    points, faces = [], []
    for i in range(sides):
        a = TAU * i / sides
        for j in range(wire_sides):
            b = TAU * j / wire_sides
            d = radius + wire * math.cos(b)
            points.append((d * math.cos(a), d * math.sin(a), wire * math.sin(b)))
    for i in range(sides):
        for j in range(wire_sides):
            a, b = i * wire_sides, ((i + 1) % sides) * wire_sides
            k = (j + 1) % wire_sides
            faces.append((a + j, b + j, b + k, a + k))
    return Piece(points, faces)


def bolt(radius=0.035, height=0.03):
    """A hex head on a washer, on z = 0."""
    r = radius
    washer = lathe([(r * 1.45, 0), (r * 1.38, height * 0.3), (0, height * 0.3)], 10)
    head = lathe([(r, height * 0.25), (r, height * 0.85), (r * 0.8, height), (0, height)], 6)
    return washer + head


def rivet(radius=0.03, height=0.018, sides=8):
    return dome(radius, height, sides, 2)


def screw(radius=0.05, height=0.03):
    """A round head with a cross slot, on z = 0."""
    head = lathe([(radius, 0), (radius, height * 0.4), (radius * 0.8, height * 0.85), (radius * 0.5, height), (0, height)], 18)
    slot = block(radius * 1.15, radius * 0.22, height * 0.3).at(0, 0, height)
    return head + slot + slot.turned(z=90)


def _frames(points, closed):
    """Tangents and two sideways directions without twist along a path."""
    p = np.asarray(points, float)
    if closed:
        t = np.roll(p, -1, axis=0) - np.roll(p, 1, axis=0)
    else:
        t = np.gradient(p, axis=0)
    t /= np.maximum(np.linalg.norm(t, axis=1), 1e-12)[:, None]
    hint = np.eye(3)[int(np.argmin(np.abs(t[0])))]
    u = np.cross(t[0], hint)
    u /= np.linalg.norm(u)
    us = [u]
    for k in range(1, len(p)):
        u = us[-1] - t[k] * np.dot(us[-1], t[k])
        us.append(u / max(np.linalg.norm(u), 1e-12))
    us = np.array(us)
    if closed:
        # Spread the leftover twist over the whole loop.
        end = us[-1] - t[0] * np.dot(us[-1], t[0])
        end /= np.linalg.norm(end)
        w0 = np.cross(t[0], us[0])
        twist = math.atan2(np.dot(end, w0), np.dot(end, us[0]))
        for k in range(len(p)):
            a = -twist * k / len(p)
            us[k] = us[k] * math.cos(a) + np.cross(t[k], us[k]) * math.sin(a)
    return p, t, us, np.cross(t, us)


def tube(points, radius, sides=10, closed=False, caps=True):
    """A round bar along a path. `radius` is a number or one per point."""
    p, _, u, w = _frames(points, closed)
    n = len(p)
    r = np.broadcast_to(np.asarray(radius, float), (n,))
    a = TAU * np.arange(sides) / sides
    ring = u[:, None] * np.cos(a)[None, :, None] + w[:, None] * np.sin(a)[None, :, None]
    points3 = (p[:, None] + ring * r[:, None, None]).reshape(-1, 3)
    faces = []
    for i in range(n if closed else n - 1):
        j = (i + 1) % n
        for k in range(sides):
            l = (k + 1) % sides
            faces.append((i * sides + k, i * sides + l, j * sides + l, j * sides + k))
    if caps and not closed:
        faces.append(tuple(range(sides))[::-1])
        faces.append(tuple((n - 1) * sides + k for k in range(sides)))
    return Piece(points3, faces)


def bent(points, radius, bend=0.12, sides=10, arc=0.09):
    """A round bar through corner points with rounded bends."""
    return tube(mm.path([np.asarray(p, float) for p in points], bend, 10.0, arc, 0.55), radius, sides)


def sweep(points, profile, up=(0, 0, 1), closed=False):
    """A bar with the cross-section `profile` [(sideways, up), ...] (counter-clockwise seen from behind, looking
    along the path; sideways is to the right)."""
    p = np.asarray(points, float)
    if closed:
        t = np.roll(p, -1, axis=0) - np.roll(p, 1, axis=0)
    else:
        t = np.gradient(p, axis=0)
    t /= np.linalg.norm(t, axis=1)[:, None]
    side = np.cross(t, np.asarray(up, float))
    side /= np.linalg.norm(side, axis=1)[:, None]
    top = np.cross(side, t)
    n, m = len(p), len(profile)
    points3 = np.concatenate([[p[i] + side[i] * a + top[i] * b for a, b in profile] for i in range(n)])
    faces = []
    for i in range(n if closed else n - 1):
        j = (i + 1) % n
        for k in range(m):
            l = (k + 1) % m
            faces.append((i * m + k, i * m + l, j * m + l, j * m + k)[::-1])
    if not closed:
        faces.append(tuple(range(m)))
        faces.append(tuple((n - 1) * m + k for k in range(m))[::-1])
    piece = Piece(points3, faces)
    return piece if _volume(piece) > 0 else Piece(piece.v, [f[::-1] for f in piece.f])


def _volume(piece):
    total = 0.0
    for f in piece.f:
        a = piece.v[f[0]]
        for i in range(1, len(f) - 1):
            total += np.dot(a, np.cross(piece.v[f[i]], piece.v[f[i + 1]]))
    return total / 6


def outward(piece):
    """Turns a closed piece inside out if its faces look inwards."""
    return piece if _volume(piece) > 0 else Piece(piece.v, [f[::-1] for f in piece.f])


def plate(outline, thickness, bevel=0.0, under=False):
    """A flat shape cut out of sheet: the closed 2D outline in XY, from z = 0 to `thickness`. The upper edge is
    rounded by `bevel`, the lower one too with `under`."""
    ring = np.asarray(outline, float)
    rows = [(-bevel, 0.0), (0.0, bevel)] if bevel and under else [(0.0, 0.0)]
    rows += [(0.0, thickness - bevel), (-bevel, thickness)] if bevel else [(0.0, thickness)]
    points = np.concatenate([np.column_stack([mm.grown(ring, d) if d else ring, np.full(len(ring), z)]) for d, z in rows])
    n = len(ring)
    faces = []
    for r in range(len(rows) - 1):
        a, b = r * n, (r + 1) * n
        faces += [(a + i, a + (i + 1) % n, b + (i + 1) % n, b + i) for i in range(n)]
    faces.append(tuple(range(n))[::-1])
    faces.append(tuple((len(rows) - 1) * n + i for i in range(n)))
    return outward(Piece(points, faces))


def framed(outline, width, thickness, bevel=0.0):
    """A flat frame: the outline with its inside cut out, `width` wide."""
    outer, inner = np.asarray(outline, float), mm.grown(outline, -width)
    rings = [(outer, 0.0), (outer, thickness - bevel)]
    if bevel:
        rings += [(mm.grown(outer, -bevel), thickness), (mm.grown(inner, bevel), thickness)]
    rings += [(inner, thickness - bevel), (inner, 0.0)]
    n = len(outer)
    points = np.concatenate([np.column_stack([r, np.full(n, z)]) for r, z in rings])
    faces = []
    for a in range(len(rings)):
        b = (a + 1) % len(rings)
        faces += [(a * n + i, a * n + (i + 1) % n, b * n + (i + 1) % n, b * n + i) for i in range(n)]
    return outward(Piece(points, faces))


def spring(radius, wire, height, turns, sides=5, steps=11):
    n = int(turns * steps)
    points = []
    for i in range(n + 1):
        t = i / n
        # The end turns lie flat, as on a real spring.
        flat = min(1.0, max(0.0, (t * turns - 0.7) / (turns - 1.4)))
        a = TAU * turns * t
        points.append((radius * math.cos(a), radius * math.sin(a), wire + (height - 2 * wire) * flat))
    return tube(points, wire, sides)


def letters(body, size, depth, bevel=0.0, slant=0.0, spacing=1.0, bold=0.0):
    """Raised letters, centred, standing on z = 0. `slant` leans them, `bold` fattens the strokes."""
    curve = bpy.data.curves.new("Letters", "FONT")
    curve.body = body
    curve.size = size
    curve.extrude = max(depth / 2 - bevel, 0.0005)
    curve.bevel_depth = bevel
    curve.bevel_resolution = 0
    curve.offset = bold
    curve.shear = slant
    curve.space_character = spacing
    curve.resolution_u = 2
    curve.align_x, curve.align_y = "CENTER", "CENTER"
    obj = tk.to_mesh(tk.add_object("Letters", curve))
    points = mm.vertex_array(obj.data)
    faces = [tuple(p.vertices) for p in obj.data.polygons]
    bpy.data.objects.remove(obj)
    points[:, 2] -= points[:, 2].min()
    points[:, 0] -= (points[:, 0].min() + points[:, 0].max()) / 2
    points[:, 1] -= (points[:, 1].min() + points[:, 1].max()) / 2
    return Piece(points, faces)


def circle(radius, count=32, at=(0, 0)):
    return np.array([(at[0] + radius * math.cos(TAU * k / count), at[1] + radius * math.sin(TAU * k / count)) for k in range(count)])


def on_surface(piece, point, normal, up=(0, 0, 1)):
    """A piece that stands on z = 0, put on a surface."""
    return piece.facing(normal, up).at(*point)


def wrap(piece, field, look, at, spin=0.0, sink=0.0):
    """Bends a flat piece (letters, badges) onto the body: its XY plane is drawn on the body seen from `look`
    around the 2D point `at`, its Z goes along the normal."""
    a = math.radians(spin)
    xy = piece.v[:, :2] @ np.array([[math.cos(a), math.sin(a)], [-math.sin(a), math.cos(a)]])
    if look == "right":
        plan = np.column_stack([-xy[:, 0] * -1, xy[:, 1]])
    elif look == "left":
        plan = np.column_stack([-xy[:, 0], xy[:, 1]])
    elif look == "front":
        plan = np.column_stack([-xy[:, 0], xy[:, 1]])
    else:
        plan = xy
    base = mm.on_body(field, plan + np.asarray(at, float), look)
    return outward(Piece(base + field.normal(base) * (piece.v[:, 2:3] - sink), piece.f))


def vector(p):
    return Vector((float(p[0]), float(p[1]), float(p[2])))
