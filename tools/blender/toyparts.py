# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Shapes for the tactical items, pickups and shots, on top of toylib (which this file never changes).

Everything returns a plain mesh object: closed, normals outward, one material slot. Collect them in a list and
hand the list to `toymodel.part`, which makes one node of the model out of it.

    import toyparts as rp
    can = rp.lathe([(0, 0), (1, 0), (1, 2), (0, 2)], "EnamelMetal", "#20242b", round=0.1)
    lid = rp.slab(rp.rect(2, 1, 0.2), 0.08, "BrushedSteel", holes=[rp.circle(0.1, 16)], at=(0, 0, 2))

Shapes are built around the origin along +Z and then placed: `at` is where the origin goes, `z` where the shape's
own Z axis points, `x` a hint for its X axis. 2D outlines are lists of (x, y), counter-clockwise.
"""

import math
import os

import bmesh
import bpy
import toylib as tk
from mathutils import Matrix, Vector

TAU = math.tau
FONTS = os.path.join(tk.ROOT, "assets", "fonts")


# ---------------------------------------------------------------------------------------------
# Placement


def frame(at=(0, 0, 0), z=(0, 0, 1), x=None):
    """A matrix with its origin at `at` and its Z axis along `z`. `x` is a hint for the X axis."""
    z = Vector(z).normalized()
    hint = Vector(x) if x is not None else (Vector((1, 0, 0)) if abs(z.x) < 0.9 else Vector((0, 1, 0)))
    y = z.cross(hint).normalized()
    m = Matrix((y.cross(z), y, z)).transposed().to_4x4()
    m.translation = Vector(at)
    return m


def facing(at, normal, up=None):
    """A matrix for things that lie on a surface: X reads to the right, Y is `up`, Z sticks out."""
    n = Vector(normal).normalized()
    up = Vector(up) if up is not None else (Vector((0, 0, 1)) if abs(n.z) < 0.9 else Vector((0, 1, 0)))
    right = up.cross(n).normalized()
    m = Matrix((right, n.cross(right), n)).transposed().to_4x4()
    m.translation = Vector(at)
    return m


def move(obj, matrix):
    """Applies a matrix (or a plain offset) to the mesh of an object."""
    m = matrix if isinstance(matrix, Matrix) else Matrix.Translation(Vector(matrix))
    obj.data.transform(m)
    if m.determinant() < 0:
        obj.data.flip_normals()
    return obj


def turn(degrees, axis="Z", about=(0, 0, 0)):
    """A rotation matrix about an axis through a point."""
    c = Matrix.Translation(Vector(about))
    axis = axis if isinstance(axis, str) else Vector(axis).normalized()
    return c @ Matrix.Rotation(math.radians(degrees), 4, axis) @ c.inverted()


def copies(obj, matrices):
    """The object once per matrix. The original is used up."""
    out = []
    for m in matrices:
        new = tk.add_object(obj.name, obj.data.copy())
        out.append(move(new, m))
    bpy.data.objects.remove(obj)
    return out


def mirrored(objects, axis=0):
    """The objects and their mirror images across x = 0 (axis 0) or y = 0 (axis 1)."""
    s = [1, 1, 1]
    s[axis] = -1
    flip = Matrix.Diagonal((*s, 1))
    out = list(objects)
    for obj in objects:
        out.append(move(tk.add_object(obj.name, obj.data.copy()), flip))
    return out


def finished(bm, slot, color, at=(0, 0, 0), z=(0, 0, 1), x=None, name="piece"):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.transform(frame(at, z, x))
    return tk.from_bmesh(name, bm, slot, color)


def round_shape(obj):
    """Marks a tube or a ball, so that `toymodel.shade` smooths it even where few sides meet at a steep angle."""
    for poly in obj.data.polygons:
        poly.use_smooth = True
    return obj


# ---------------------------------------------------------------------------------------------
# Outlines


def circle(radius, count=24, at=(0, 0), start=0.0):
    return [(at[0] + radius * math.cos(start + TAU * i / count), at[1] + radius * math.sin(start + TAU * i / count))
            for i in range(count)]


def arc(radius, a0, a1, count, at=(0, 0)):
    """Points on an arc between two angles in degrees, both ends included."""
    out = []
    for i in range(count + 1):
        a = math.radians(a0 + (a1 - a0) * i / count)
        out.append((at[0] + radius * math.cos(a), at[1] + radius * math.sin(a)))
    return out


def rect(w, h, radius=0.0, at=(0, 0), steps=3):
    """A rectangle with round corners, centred on `at`."""
    pts = [(at[0] - w / 2, at[1] - h / 2), (at[0] + w / 2, at[1] - h / 2), (at[0] + w / 2, at[1] + h / 2), (at[0] - w / 2, at[1] + h / 2)]
    return fillet(pts, radius, steps) if radius else pts


def slot_hole(length, width, at=(0, 0), angle=0.0, steps=5):
    """An oblong hole."""
    r, half = width / 2, (length - width) / 2
    pts = arc(r, -90, 90, steps, (half, 0)) + arc(r, 90, 270, steps, (-half, 0))
    c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    return [(at[0] + x * c - y * s, at[1] + x * s + y * c) for x, y in pts]


def star(points, outer, inner, at=(0, 0), start=math.pi / 2):
    return [(at[0] + (outer if i % 2 == 0 else inner) * math.cos(start + math.pi * i / points),
             at[1] + (outer if i % 2 == 0 else inner) * math.sin(start + math.pi * i / points)) for i in range(2 * points)]


def fillet(points, radius, steps=3, closed=True):
    """Rounds the corners of a polygon (or of an open line). `radius` is a number or one per point."""
    pts = [Vector(p) for p in points]
    n = len(pts)
    radii = list(radius) if isinstance(radius, (list, tuple)) else [radius] * n
    out = []
    for i, p in enumerate(pts):
        if radii[i] <= 1e-6 or (not closed and i in (0, n - 1)):
            out.append(tuple(p))
            continue
        a, b = pts[i - 1], pts[(i + 1) % n]
        u, v = a - p, b - p
        lu, lv = u.length, v.length
        if lu < 1e-9 or lv < 1e-9:
            continue
        u /= lu
        v /= lv
        angle = math.acos(max(-1.0, min(1.0, u.dot(v))))
        if angle < 1e-3 or math.pi - angle < 1e-3:
            out.append(tuple(p))
            continue
        # Half an edge is the most one corner may take; at the open ends of a line, all of it.
        room = min(lu * (1.0 if not closed and i == 1 else 0.5), lv * (1.0 if not closed and i == n - 2 else 0.5))
        t = min(radii[i] / math.tan(angle / 2), room)
        r = t * math.tan(angle / 2)
        center = p + (u + v).normalized() * (r / math.sin(angle / 2))
        s1, s2 = p + u * t - center, p + v * t - center
        a1 = math.atan2(s1.y, s1.x)
        da = (math.atan2(s2.y, s2.x) - a1 + math.pi) % TAU - math.pi
        for k in range(steps + 1):
            q = a1 + da * k / steps
            out.append((center.x + r * math.cos(q), center.y + r * math.sin(q)))
    return out


def area(points):
    return 0.5 * sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))


def offset(points, distance):
    """A closed outline moved inwards (to the left of its direction) by `distance`."""
    n = len(points)
    out = []
    for i in range(n):
        a, p, b = Vector(points[i - 1]), Vector(points[i]), Vector(points[(i + 1) % n])
        d1, d2 = (p - a), (b - p)
        if d1.length < 1e-9 or d2.length < 1e-9:
            out.append(tuple(p))
            continue
        d1.normalize()
        d2.normalize()
        n1, n2 = Vector((-d1.y, d1.x)), Vector((-d2.y, d2.x))
        miter = (n1 + n2) / max(0.35, 1.0 + n1.dot(n2))
        out.append((p.x + miter.x * distance, p.y + miter.y * distance))
    return out


def strip(path, thickness, side=0.0):
    """The outline of a bent sheet: an open line with a thickness. `side` -1..1 moves the line to one face."""
    pts = [Vector(p) for p in path]
    left, right = [], []
    for i, p in enumerate(pts):
        d1 = (p - pts[i - 1]).normalized() if i else (pts[1] - p).normalized()
        d2 = (pts[i + 1] - p).normalized() if i + 1 < len(pts) else d1
        n1, n2 = Vector((-d1.y, d1.x)), Vector((-d2.y, d2.x))
        miter = (n1 + n2) / max(0.35, 1.0 + n1.dot(n2))
        left.append(tuple(p + miter * thickness * (0.5 - side / 2)))
        right.append(tuple(p - miter * thickness * (0.5 + side / 2)))
    out = right + left[::-1]
    return out if area(out) > 0 else out[::-1]


# ---------------------------------------------------------------------------------------------
# Solids


def slab(outline, thickness, slot, color=None, holes=(), edge=0.014, steps=1, at=(0, 0, 0), z=(0, 0, 1), x=None):
    """A plate cut from sheet, with rounded rims and any number of holes, centred on its thickness. Also the way
    to make anything with a constant cross-section: the outline is the section, the thickness its length."""
    loops = [list(outline) if area(list(outline)) > 0 else list(outline)[::-1]]
    loops += [list(h) if area(list(h)) < 0 else list(h)[::-1] for h in holes]
    h = thickness / 2
    e = min(edge, h * 0.95)
    rows = []
    for k in range(steps + 1 if e > 1e-6 else 1):
        a = math.pi / 2 * k / steps if e > 1e-6 else math.pi / 2
        rows.append((e * (1 - math.sin(a)), -h + e * (1 - math.cos(a)) if e > 1e-6 else -h))
    rows += [(inset, -height) for inset, height in reversed(rows)]
    bm = bmesh.new()
    rims = ([], [])
    for loop in loops:
        rings = [[bm.verts.new((*p, height)) for p in offset(loop, inset)] for inset, height in rows]
        n = len(loop)
        for a, b in zip(rings, rings[1:]):
            for i in range(n):
                bm.faces.new((a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]))
        for ring, edges in ((rings[0], rims[0]), (rings[-1], rims[1])):
            edges += [bm.edges.get((ring[i], ring[(i + 1) % n])) for i in range(n)]
    for edges, up in zip(rims, (-1, 1)):
        bmesh.ops.triangle_fill(bm, use_beauty=True, edges=edges, normal=(0, 0, up))
    return finished(bm, slot, color, at, z, x)


def lathe(profile, slot, color=None, sides=32, round=0.0, steps=3, closed=False, at=(0, 0, 0), z=(0, 0, 1), x=None):
    """Spins (radius, height) pairs around the Z axis. Open profiles get flat ends; `closed` ones become rings.
    `round` (a number, or one per point) rounds the corners."""
    prof = fillet(profile, round, steps, closed) if round else list(profile)
    bm = bmesh.new()
    turns = [(math.cos(TAU * k / sides), math.sin(TAU * k / sides)) for k in range(sides)]
    rings = []
    for r, h in prof:
        rings.append([bm.verts.new((0, 0, h))] if r < 1e-6 else [bm.verts.new((r * c, r * s, h)) for c, s in turns])
    pairs = list(zip(rings, rings[1:])) + ([(rings[-1], rings[0])] if closed else [])
    for a, b in pairs:
        for k in range(sides):
            j = (k + 1) % sides
            if len(a) > 1 and len(b) > 1:
                bm.faces.new((a[k], a[j], b[j], b[k]))
            elif len(b) > 1:
                bm.faces.new((a[0], b[j], b[k]))
            elif len(a) > 1:
                bm.faces.new((a[k], a[j], b[0]))
    if not closed:
        for ring in (rings[0], rings[-1]):
            if len(ring) > 1:
                bm.faces.new(ring)
    return finished(bm, slot, color, at, z, x)


def disc(radius, thickness, slot, color=None, sides=32, edge=0.015, at=(0, 0, 0), z=(0, 0, 1), steps=2):
    """A round plate centred on its thickness."""
    h = thickness / 2
    e = min(edge, h * 0.95)
    return lathe([(0, -h), (radius, -h), (radius, h), (0, h)], slot, color, sides, [0, e, e, 0], steps, at=at, z=z)


def ring(radius, wire, slot, color=None, sides=32, section=10, at=(0, 0, 0), z=(0, 0, 1), flat=1.0):
    """A torus. `flat` squashes the wire along the axis."""
    return round_shape(lathe([(radius + r, h * flat) for r, h in circle(wire, section)], slot, color, sides, closed=True, at=at, z=z))


def box(size, slot, color=None, at=(0, 0, 0), bevel=0.03, segments=2, z=(0, 0, 1), x=None):
    """A box with rounded edges."""
    obj = tk.box("box", size, (0, 0, 0), slot, color, min(bevel, min(size) * 0.49), segments)
    return move(obj, frame(at, z, x))


def rod(p0, p1, radius, slot, color=None, sides=14, edge=0.0, radius2=None):
    """A round bar or cone between two points."""
    p0, p1 = Vector(p0), Vector(p1)
    r2 = radius if radius2 is None else radius2
    length = (p1 - p0).length
    return lathe([(0, 0), (radius, 0), (r2, length), (0, length)], slot, color, sides, [0, edge, edge, 0], 2, at=p0, z=p1 - p0)


def ball(radius, slot, color=None, at=(0, 0, 0), sides=18, rings=9, squash=1.0, z=(0, 0, 1)):
    """A sphere, optionally squashed along its axis."""
    prof = [(radius * math.sin(math.pi * k / rings), -radius * squash * math.cos(math.pi * k / rings)) for k in range(rings + 1)]
    return round_shape(lathe(prof, slot, color, sides, at=at, z=z))


def arc_bar(r0, r1, z0, z1, a0, a1, slot, color=None, steps=4):
    """A curved block around the Z axis between two radii, two heights and two angles in degrees."""
    bm = bmesh.new()
    rings = []
    for i in range(steps + 1):
        a = math.radians(a0 + (a1 - a0) * i / steps)
        c, s = math.cos(a), math.sin(a)
        rings.append([bm.verts.new((r * c, r * s, h)) for r, h in ((r0, z0), (r1, z0), (r1, z1), (r0, z1))])
    for a, b in zip(rings, rings[1:]):
        for k in range(4):
            bm.faces.new((a[k], a[(k + 1) % 4], b[(k + 1) % 4], b[k]))
    bm.faces.new(rings[0])
    bm.faces.new(rings[-1])
    return finished(bm, slot, color)


def loft(sections, slot, color=None):
    """Skins rings of 3D points; all rings have the same number of points."""
    return tk.loft("loft", sections, True, slot, color)


def squircle(rx, ry, power=4.0, count=32, z=0.0, at=(0, 0)):
    """A 3D ring between an ellipse (power 2) and a rectangle (high power)."""
    out = []
    for i in range(count):
        c, s = math.cos(TAU * (i + 0.5) / count), math.sin(TAU * (i + 0.5) / count)
        out.append((at[0] + rx * math.copysign(abs(c) ** (2 / power), c), at[1] + ry * math.copysign(abs(s) ** (2 / power), s), z))
    return out


# ---------------------------------------------------------------------------------------------
# Along a path


def smooth_path(points, steps=6, closed=False):
    """A soft curve through control points."""
    pts = [Vector(p) for p in points]
    n = len(pts)
    out = []
    for i in range(n if closed else n - 1):
        p1, p2 = pts[i], pts[(i + 1) % n]
        p0 = pts[i - 1] if (closed or i > 0) else p1 * 2 - p2
        p3 = pts[(i + 2) % n] if (closed or i + 2 < n) else p2 * 2 - p1
        for k in range(steps):
            t = k / steps
            out.append(0.5 * (2 * p1 + (p2 - p0) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t + (3 * p1 - p0 - 3 * p2 + p3) * t ** 3))
    if not closed:
        out.append(pts[-1])
    return out


def sweep(path, section, slot, color=None, closed=False, scale=None, up=None):
    """Pushes a 2D outline along a path. `scale` is a list with one size factor per path point; `up` says where
    the outline's Y axis points at the start."""
    pts = [Vector(p) for p in path]
    n = len(pts)
    bm = bmesh.new()
    normal = None
    rings = []
    for i, p in enumerate(pts):
        a = pts[i - 1] if (closed or i > 0) else p
        b = pts[(i + 1) % n] if (closed or i + 1 < n) else p
        along = (b - a).normalized()
        if normal is None:
            hint = Vector(up) if up is not None else (Vector((0, 0, 1)) if abs(along.z) < 0.9 else Vector((0, 1, 0)))
            normal = hint
        normal = (normal - along * normal.dot(along)).normalized()
        side = normal.cross(along).normalized()
        f = scale[i] if scale else 1.0
        rings.append([bm.verts.new(p + (side * x + normal * y) * f) for x, y in section])
    m = len(section)
    for a, b in list(zip(rings, rings[1:])) + ([(rings[-1], rings[0])] if closed else []):
        for k in range(m):
            bm.faces.new((a[k], a[(k + 1) % m], b[(k + 1) % m], b[k]))
    if not closed:
        bm.faces.new(rings[0])
        bm.faces.new(rings[-1])
    return finished(bm, slot, color)


def hose(points, radius, slot, color=None, sides=10, steps=6, ribs=0.0, depth=0.16, closed=False):
    """A round cable or hose through control points. `ribs` is the distance between corrugations."""
    path = smooth_path(points, steps, closed) if steps else [Vector(p) for p in points]
    scale = None
    if ribs:
        dense = [path[0]]
        for a, b in zip(path, path[1:]):
            count = max(1, round_up((b - a).length / (ribs / 4)))
            dense += [a.lerp(b, (k + 1) / count) for k in range(count)]
        path = dense
        scale = [1.0 if i % 4 < 2 else 1.0 - depth for i in range(len(path))]
    return round_shape(sweep(path, circle(radius, sides), slot, color, closed, scale))


def round_up(x):
    return int(math.ceil(x - 1e-9))


def coil(radius, pitch, turns, wire, slot, color=None, at=(0, 0, 0), z=(0, 0, 1), per_turn=20, sides=7, taper=0.0):
    """Wire wound around the Z axis, starting at z = 0. `taper` shrinks the radius towards the top."""
    count = int(turns * per_turn)
    path = []
    for i in range(count + 1):
        a = TAU * i / per_turn
        r = radius * (1 - taper * i / count)
        path.append((r * math.cos(a), r * math.sin(a), pitch * i / per_turn))
    return round_shape(move(sweep(path, circle(wire, sides), slot, color), frame(at, z)))


def goo(balls, slot, color=None, fineness=0.045, budget=600):
    """Liquid that ran together: a list of (position, radius)."""
    data = bpy.data.metaballs.new(f"goo{len(bpy.data.metaballs)}x")
    data.resolution = data.render_resolution = fineness
    data.threshold = 0.35
    for at, radius in balls:
        element = data.elements.new(type="BALL")
        element.co = Vector(at)
        element.radius = radius * 1.55
        element.stiffness = 2.0
    obj = bpy.data.objects.new(f"goo{len(bpy.data.metaballs)}x", data)
    bpy.context.scene.collection.objects.link(obj)
    obj = tk.to_mesh(obj)
    faces = sum(len(p.vertices) - 2 for p in obj.data.polygons)
    if faces > budget:
        obj = tk.modify(obj, "DECIMATE", ratio=budget / faces)
    return round_shape(tk.paint(obj, slot, color))


def drip(top, length, radius, slant=(0, 0)):
    """Balls for `goo`: a run of liquid that hangs down from `top` and ends in a drop."""
    out = []
    count = max(3, round_up(length / (radius * 0.55)))
    for i in range(count + 1):
        t = i / count
        thick = radius * (0.95 - 0.45 * math.sin(math.pi * min(1.0, t * 1.25)) if t < 0.8 else 1.0)
        out.append(((top[0] + slant[0] * t, top[1] + slant[1] * t, top[2] - length * t), thick))
    return out


# ---------------------------------------------------------------------------------------------
# Small hardware


def bolt(at, normal, radius=0.05, height=0.045, slot="ZincAlloy", washer=True):
    """A hex bolt with a chamfered head, sunk a little into the surface."""
    parts = [lathe([(0, -0.02), (radius, -0.02), (radius, height * 0.72), (radius * 0.84, height), (0, height)], slot, None, 6)]
    if washer:
        parts.append(lathe([(0, -0.015), (radius * 1.42, -0.015), (radius * 1.42, height * 0.16), (radius * 1.3, height * 0.24), (0, height * 0.24)], slot, None, 12))
    return move(tk.join("bolt", parts), frame(at, normal))


def rivet(at, normal, radius=0.04, slot="ZincAlloy", color=None, sides=10):
    """A domed rivet head."""
    prof = [(0, -0.015), (radius, -0.015), (radius, 0.004), (radius * 0.82, radius * 0.42), (radius * 0.45, radius * 0.62), (0, radius * 0.68)]
    return lathe(prof, slot, color, sides, at=at, z=normal)


def screw(at, normal, radius=0.05, slot="ZincAlloy", spin=20.0):
    """A pan-head screw with a real cross recess: toys are held together by these."""
    a, b = radius * 0.17, radius * 0.62
    cross = [(a, a), (a, b), (-a, b), (-a, a), (-b, a), (-b, -a), (-a, -a), (-a, -b), (a, -b), (a, -a), (b, -a), (b, a)]
    head = slab(circle(radius, 14), radius * 0.62, slot, None, [cross], radius * 0.24, 1, at=(0, 0, radius * 0.24))
    floor = disc(radius * 0.7, 0.012, "InteriorDark", None, 8, 0.0, at=(0, 0, 0.004))
    return move(tk.join("screw", [head, floor]), frame(at, normal) @ turn(spin))


def row(maker, start, end, count, *args, **kw):
    """`maker(at, ...)` at evenly spaced points on a line."""
    a, b = Vector(start), Vector(end)
    return [maker(a.lerp(b, i / max(1, count - 1)), *args, **kw) for i in range(count)]


def hinge(at, length, radius=0.04, axis=(1, 0, 0), slot="Chrome", knuckles=3):
    """Knuckles on a pin."""
    a = Vector(axis).normalized()
    start = Vector(at) - a * (length / 2)
    parts = [rod(start - a * radius * 0.5, start + a * (length + radius * 0.5), radius * 0.55, slot, None, 8)]
    step = length / knuckles
    for i in range(knuckles):
        parts.append(rod(start + a * (i * step + 0.008), start + a * ((i + 1) * step - 0.008), radius, slot, None, 12, radius * 0.2))
    return parts


def text(body, size, depth, slot, color=None, at=(0, 0, 0), normal=(0, 0, 1), up=None, font="Bold", spacing=1.0, curve=2):
    """Raised letters on a surface, `size` is the height of a capital letter, sunk 0.006 into it. `curve` is the
    number of steps in each bow; 1 is enough for small print."""
    steps = curve
    curve = bpy.data.curves.new("text", "FONT")
    curve.body = body
    curve.font = bpy.data.fonts.load(os.path.join(FONTS, f"NotoSans-{font}.ttf"), check_existing=True)
    curve.size = size / 0.714
    curve.extrude = depth / 2
    curve.resolution_u = steps
    curve.space_character = spacing
    curve.align_x, curve.align_y = "CENTER", "CENTER"
    obj = bpy.data.objects.new("text", curve)
    bpy.context.scene.collection.objects.link(obj)
    obj = tk.paint(weld(tk.to_mesh(obj)), slot, color)
    move(obj, (0, 0, depth / 2 - 0.006))
    return move(obj, facing(at, normal, up))


def weld(obj, distance=1e-5):
    """Merges vertices that sit in the same place. Curves and text come with loose rims."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=distance)
    bm.to_mesh(obj.data)
    bm.free()
    return obj


def on_surface(outline, height, slot, color=None, at=(0, 0, 0), normal=(0, 0, 1), up=None, holes=(), edge=0.0):
    """A flat emblem or label lying on a surface, sunk 0.006 into it."""
    obj = slab(outline, height, slot, color, holes, edge or height * 0.35)
    move(obj, (0, 0, height / 2 - 0.006))
    return move(obj, facing(at, normal, up))


def wrap(objects, radius, center=(0, 0), angle=0.0, detail=0.12):
    """Bends things built flat in the XY plane (Z outwards) around an upright cylinder. `angle` 0 puts the middle
    of the label at the rear (-Y), 90 on the right (+X)."""
    for obj in objects:
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        # Long edges have to be able to bend.
        for _ in range(6):
            long_edges = [e for e in bm.edges if abs(e.verts[0].co.x - e.verts[1].co.x) > detail]
            if not long_edges:
                break
            bmesh.ops.subdivide_edges(bm, edges=long_edges, cuts=1)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
        for v in bm.verts:
            a = v.co.x / radius + math.radians(angle) - math.pi / 2
            r = radius + v.co.z
            v.co = Vector((center[0] + r * math.cos(a), center[1] + r * math.sin(a), v.co.y))
        bm.to_mesh(obj.data)
        bm.free()
    return objects


def wrap_across(objects, radius, center=(0, 0, 0), angle=0.0, detail=0.1):
    """Like `wrap` for a lying cylinder along X: the label keeps its width and bends top to bottom. `angle` 0 puts it
    at the rear (-Y), 90 on top."""
    for obj in objects:
        # Turned on its side the label is a job for `wrap`, turned back it lies on the drum.
        move(obj, turn(90))
        wrap([obj], radius, detail=detail)
        move(obj, turn(90, "Y"))
        move(obj, turn(-angle, "X"))
        move(obj, center)
    return objects


def hazard(length, height, at, normal, up=None, stripes=6, base="#f0b61e", dark="#16171a", thick=0.03):
    """A hazard strip: a painted bar with raised dark parallelograms."""
    parts = [slab(rect(length, height, height * 0.12), thick, "EnamelMetal", base, edge=thick * 0.3)]
    step = length / stripes
    for i in range(stripes):
        x = -length / 2 + step * (i + 0.5)
        w, lean = step * 0.26, height * 0.42
        lo, hi = -length / 2 + 0.012, length / 2 - 0.012
        y = height / 2 - 0.012
        outline = [(x - w - lean * 0.5, -y), (x + w - lean * 0.5, -y), (x + w + lean * 0.5, y), (x - w + lean * 0.5, y)]
        outline = [(max(lo, min(hi, px)), py) for px, py in outline]
        parts.append(slab(outline, 0.016, "EnamelMetal", dark, edge=0.004, at=(0, 0, thick / 2 + 0.002)))
    return [move(p, facing(at, normal, up)) for p in parts]


def crown_cap(radius, height, slot, color=None, flutes=21, at=(0, 0, 0), z=(0, 0, 1), per_flute=4, inside=True):
    """A crown cap: a domed top with a fluted skirt that opens downwards. The top is at `height`."""
    sides = flutes * per_flute
    # (radius, height, depth of the flutes) from the middle of the top, over the shoulder, down the skirt.
    rows = [(0.0, 1.0, 0), (0.45, 1.0, 0), (0.74, 0.985, 0), (0.86, 0.93, 0.05), (0.915, 0.80, 0.3), (0.94, 0.55, 0.75), (0.965, 0.28, 1.0), (1.0, 0.03, 1.1)]
    wall = 0.05
    if inside:
        rows += [(1.0 - wall, 0.0, 1.1), (0.965 - wall, 0.26, 1.0), (0.94 - wall, 0.5, 0.75), (0.80, 0.80, 0), (0.45, 0.86, 0), (0.0, 0.86, 0)]
    else:
        rows = rows[:4] + rows[5:] + [(0.9, 0.0, 0.6), (0.0, 0.0, 0)]
    bm = bmesh.new()
    rings = []
    for r, h, d in rows:
        if r == 0:
            rings.append([bm.verts.new((0, 0, h * height))])
            continue
        line = []
        for k in range(sides):
            a = TAU * k / sides
            f = 1 + d * 0.042 * math.cos(TAU * k / per_flute)
            line.append(bm.verts.new((radius * r * f * math.cos(a), radius * r * f * math.sin(a), h * height)))
        rings.append(line)
    for a, b in zip(rings, rings[1:]):
        for k in range(sides):
            j = (k + 1) % sides
            if len(a) == 1:
                bm.faces.new((a[0], b[k], b[j]))
            elif len(b) == 1:
                bm.faces.new((a[k], a[j], b[0]))
            else:
                bm.faces.new((a[k], a[j], b[j], b[k]))
    return finished(bm, slot, color, at, z)
