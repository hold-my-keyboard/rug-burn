# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Flat outlines, paths, and the closed shapes that `wlib.Mesh` puts together.

An outline is a list of (x, y) points, counter-clockwise. A shape is (points, faces, uvs per face
corner): closed, normals outwards, UVs in centimetres. Nothing here knows about levels of detail.
"""

import functools
import math

import bpy
from mathutils import Euler, Matrix, Vector

TAU = math.tau


# ---------------------------------------------------------------------------------------------
# Outlines and paths


def circle(radius, count, phase=0.0, center=(0.0, 0.0)):
    """Points on a circle, counter-clockwise from `phase` (degrees)."""
    p = math.radians(phase)
    return [(center[0] + radius * math.cos(p + TAU * i / count),
             center[1] + radius * math.sin(p + TAU * i / count)) for i in range(count)]


def arc(radius, start, end, steps, center=(0.0, 0.0)):
    """Points from angle `start` to `end` (degrees), both included."""
    out = []
    for i in range(steps + 1):
        a = math.radians(start + (end - start) * i / steps)
        out.append((center[0] + radius * math.cos(a), center[1] + radius * math.sin(a)))
    return out


def sector(inner, outer, start, end, steps=4):
    """Outline of a piece of a ring."""
    return arc(outer, start, end, steps) + arc(inner, end, start, steps)


def rect(width, height, center=(0.0, 0.0)):
    (x, y), w, h = center, width / 2, height / 2
    return [(x - w, y - h), (x + w, y - h), (x + w, y + h), (x - w, y + h)]


def holed(outline, center, radius, count=28):
    """An outline and a round hole in it as two lists of matching points, for `Mesh.plate`. Every
    point of the outline must be visible from the middle of the hole."""
    cx, cy = center
    corners = [(math.atan2(y - cy, x - cx) % TAU, x, y) for x, y in (p[:2] for p in outline)]
    turns = sorted({round(a, 5) for a, _, _ in corners} | {round(TAU * i / count, 5) for i in range(count)})
    outer = []
    for a in turns:
        dx, dy, best = math.cos(a), math.sin(a), None
        for (_, x0, y0), (_, x1, y1) in zip(corners, corners[1:] + corners[:1]):
            ex, ey = x1 - x0, y1 - y0
            det = ex * dy - ey * dx
            if abs(det) < 1e-12:
                continue
            t = ((y0 - cy) * dx - (x0 - cx) * dy) / det
            far = ((x0 - cx) + ex * t) * dx + ((y0 - cy) + ey * t) * dy
            if -1e-6 <= t <= 1 + 1e-6 and far > 0 and (best is None or far > best):
                best = far
        outer.append((cx + dx * best, cy + dy * best))
    return outer, [(cx + radius * math.cos(a), cy + radius * math.sin(a)) for a in turns]


def signed_area(points):
    return 0.5 * sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))


def hull(points):
    """Convex hull, counter-clockwise."""
    pts = sorted({(round(x, 6), round(y, 6)) for x, y in points})

    def half(sequence):
        chain = []
        for p in sequence:
            while len(chain) >= 2 and ((chain[-1][0] - chain[-2][0]) * (p[1] - chain[-2][1])
                                       - (chain[-1][1] - chain[-2][1]) * (p[0] - chain[-2][0])) <= 0:
                chain.pop()
            chain.append(p)
        return chain[:-1]

    return half(pts) + half(reversed(pts))


def inset(points, distance):
    """Moves every edge of a counter-clockwise outline inwards (negative: outwards)."""
    out = []
    for i, p in enumerate(points):
        p, a, b = Vector(p), Vector(points[i - 1]), Vector(points[(i + 1) % len(points)])
        d1, d2 = (p - a), (b - p)
        d1 = d1.normalized() if d1.length > 1e-9 else d2.normalized()
        d2 = d2.normalized() if d2.length > 1e-9 else d1
        n1, n2 = Vector((-d1.y, d1.x)), Vector((-d2.y, d2.x))
        middle = n1 + n2
        middle = middle.normalized() if middle.length > 1e-6 else n1
        q = p + middle * (distance / max(0.45, middle.dot(n1)))
        out.append((q.x, q.y))
    return out


def rounded(points, size, steps=2, closed=True):
    """Rounds the corners of an outline (or of an open profile). A third number on a point is its own
    size."""
    pts = [Vector(p[:2]) for p in points]
    out = []
    for i, p in enumerate(pts):
        own = points[i][2] if len(points[i]) > 2 else size
        if own <= 0 or steps < 1 or (not closed and i in (0, len(pts) - 1)):
            out.append((p.x, p.y))
            continue
        d1, d2 = p - pts[i - 1], pts[(i + 1) % len(pts)] - p
        if d1.length < 1e-6 or d2.length < 1e-6 or d1.normalized().dot(d2.normalized()) > 0.95:
            out.append((p.x, p.y))
            continue
        back = min(own, 0.48 * d1.length, 0.48 * d2.length)
        a, b = p - d1.normalized() * back, p + d2.normalized() * back
        for s in range(steps + 1):
            t = s / steps
            q = a * (1 - t) ** 2 + p * (2 * t * (1 - t)) + b * t * t
            out.append((q.x, q.y))
    return out


def gear_outline(teeth, r_root, r_tip, fill=0.5, flank=0.25, phase=0.0):
    """A gear or knurled knob with trapezoid teeth."""
    step, out = TAU / teeth, []
    for k in range(teeth):
        c = math.radians(phase) + (k + 0.5) * step
        root, tip = fill * step / 2, fill * step / 2 * (1 - 2 * flank)
        for da, r in ((-root, r_root), (-tip, r_tip), (tip, r_tip), (root, r_root)):
            out.append((r * math.cos(c + da), r * math.sin(c + da)))
    return out


def saw_outline(teeth, r_root, r_tip, phase=0.0, hook=0.05):
    """A circular saw blade: teeth with a round gullet in front of each. Cuts counter-clockwise.
    Blades with a hole need `hook` below 0: every point must be visible from the middle."""
    step, out = TAU / teeth, []
    depth = r_tip - r_root
    for k in range(teeth):
        a = math.radians(phase) + k * step
        for turn, r in ((0.0, r_tip), (-hook, r_tip - 0.55 * depth), (0.05, r_root + 0.12 * depth),
                        (0.22, r_root), (0.42, r_root + 0.22 * depth), (0.72, r_tip - 0.18 * depth)):
            out.append((r * math.cos(a + turn * step), r * math.sin(a + turn * step)))
    return out


def smooth_path(points, per_segment=8, closed=False):
    """A curve through the points: cables and hoses that bend like cables."""
    pts = [Vector(p) for p in points]
    n, out = len(pts), []
    for i in range(n if closed else n - 1):
        p0 = pts[(i - 1) % n] if (closed or i > 0) else pts[0] * 2 - pts[1]
        p1, p2 = pts[i], pts[(i + 1) % n]
        p3 = pts[(i + 2) % n] if (closed or i + 2 < n) else pts[-1] * 2 - pts[-2]
        for s in range(per_segment):
            t = s / per_segment
            out.append(0.5 * ((2 * p1) + (p2 - p0) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t
                              + (3 * p1 - p0 - 3 * p2 + p3) * t ** 3))
    return out if closed else out + [pts[-1]]


def thin_out(points, tolerance, closed=False):
    """Indices of the points that are needed to stay within `tolerance` of the whole line."""
    pts = [Vector(p) for p in points]
    if tolerance <= 0 or len(pts) < 4:
        return list(range(len(pts)))

    def between(first, last):
        a, b = pts[first % len(pts)], pts[last % len(pts)]
        run = b - a
        worst, at = 0.0, None
        for i in range(first + 1, last):
            p = pts[i % len(pts)]
            t = 0.0 if run.length_squared < 1e-12 else max(0.0, min(1.0, (p - a).dot(run) / run.length_squared))
            off = (p - (a + run * t)).length
            if off > worst:
                worst, at = off, i
        if worst <= tolerance:
            return []
        return between(first, at) + [at] + between(at, last)

    if not closed:
        return [0] + between(0, len(pts) - 1) + [len(pts) - 1]
    far = max(range(len(pts)), key=lambda i: (pts[i] - pts[0]).length)
    keep = [0] + between(0, far) + [far] + [i % len(pts) for i in between(far, len(pts))]
    return sorted(set(keep))


# ---------------------------------------------------------------------------------------------
# Placement

_AXES = {"X": (1, 0, 0), "-X": (-1, 0, 0), "Y": (0, 1, 0), "-Y": (0, -1, 0), "Z": (0, 0, 1), "-Z": (0, 0, -1)}


def direction(axis):
    """A unit vector from a name like "Y" or "-X", or from any three numbers."""
    return Vector(_AXES[axis] if isinstance(axis, str) else axis).normalized()


def turn_to(axis):
    """The turn that points the Z axis of a shape along `axis`."""
    to = direction(axis)
    if to.z < -0.999999:
        return Matrix.Rotation(math.pi, 4, "X")
    return Vector((0, 0, 1)).rotation_difference(to).to_matrix().to_4x4()


def placed(pos=(0, 0, 0), rot=(0, 0, 0), scale=1.0):
    """Scale, then turn (degrees, X then Y then Z), then move."""
    scale = (scale,) * 3 if isinstance(scale, (int, float)) else scale
    turn = Euler([math.radians(a) for a in rot], "XYZ").to_matrix().to_4x4()
    return Matrix.Translation(Vector(pos)) @ turn @ Matrix.Diagonal((*scale, 1.0))


def around(center, radius, count, axis="Y", phase=0.0):
    """Points around an axis with the outward direction of each: [(position, outward), ...]."""
    turn = turn_to(axis)
    out = []
    for x, y in circle(1.0, count, phase):
        d = turn @ Vector((x, y, 0))
        out.append((Vector(center) + d * radius, d))
    return out


# ---------------------------------------------------------------------------------------------
# Shapes: (points, faces, uvs per face corner), closed, normals outwards, UVs in centimetres


def _box_uvs(points, faces):
    uvs = []
    for face in faces:
        a = Vector((0, 0, 0))
        for i, v in enumerate(face):  # Newell normal, also right for long thin polygons
            p, q = points[v], points[face[(i + 1) % len(face)]]
            a += Vector(((p[1] - q[1]) * (p[2] + q[2]), (p[2] - q[2]) * (p[0] + q[0]), (p[0] - q[0]) * (p[1] + q[1])))
        axis = max(range(3), key=lambda i: abs(a[i]))
        pick = {0: (1, 2), 1: (0, 2), 2: (0, 1)}[axis]
        uvs.append([(points[v][pick[0]], points[v][pick[1]]) for v in face])
    return uvs


def _loft(rings, loop=False):
    """Skins rings of equally many points. Without `loop` the two ends are closed with a face."""
    n = len(rings[0])
    points = [tuple(p) for ring in rings for p in ring]
    faces = []
    count = len(rings)
    for i in range(count if loop else count - 1):
        a, b = i * n, ((i + 1) % count) * n
        faces += [(a + j, a + (j + 1) % n, b + (j + 1) % n, b + j) for j in range(n)]
    if not loop:
        faces.append(tuple(reversed(range(n))))
        faces.append(tuple(range((count - 1) * n, count * n)))
    return points, faces, _box_uvs(points, faces)


@functools.lru_cache(maxsize=4096)
def prism_shape(outline, depth, bevel, steps):
    h = depth / 2
    rings = []
    for side in (-1, 1):
        ring = []
        for s in range(steps + 1 if bevel > 0 else 1):
            a = math.pi / 2 * (s / steps if bevel > 0 else 1)
            pulled = bevel * (1 - math.sin(a))
            flat = inset(outline, pulled) if pulled > 1e-6 else outline
            z = h - bevel * (1 - math.cos(a))
            ring.append([(x, y, side * z) for x, y in flat])
        rings += ring if side < 0 else ring[::-1]
    return _loft(rings)


@functools.lru_cache(maxsize=1024)
def plate_shape(outer, inner, depth, bevel, crisp_hole):
    h = depth / 2
    if bevel > 0 and crisp_hole:
        loop = [(inset(outer, bevel), -h), (outer, bevel - h), (outer, h - bevel), (inset(outer, bevel), h),
                (inner, h), (inner, -h)]
    elif bevel > 0:
        loop = [(inset(outer, bevel), -h), (outer, bevel - h), (outer, h - bevel), (inset(outer, bevel), h),
                (inset(inner, -bevel), h), (inner, h - bevel), (inner, bevel - h), (inset(inner, -bevel), -h)]
    else:
        loop = [(outer, -h), (outer, h), (inner, h), (inner, -h)]
    return _loft([[(x, y, z) for x, y in flat] for flat, z in loop], loop=True)


@functools.lru_cache(maxsize=4096)
def lathe_shape(profile, sides, loop, phase):
    points, faces, uvs, rings = [], [], [], []
    widest = max(r for r, _ in profile)
    turn = [math.radians(phase) + TAU * j / sides for j in range(sides)]
    for r, z in profile:
        start = len(points)
        if r < 1e-6:
            points.append((0.0, 0.0, z))
            rings.append([start] * sides)
        else:
            points += [(r * math.cos(t), r * math.sin(t), z) for t in turn]
            rings.append(list(range(start, start + sides)))
    length = [0.0]
    for a, b in zip(profile, profile[1:] + profile[:1]):
        length.append(length[-1] + math.hypot(a[0] - b[0], a[1] - b[1]))
    for i in range(len(profile) if loop else len(profile) - 1):
        k = (i + 1) % len(profile)
        (r0, z0), (r1, z1) = profile[i], profile[k]
        flat = abs(r1 - r0) > 1.5 * abs(z1 - z0)  # a disc: map it from the front, not around
        for j in range(sides):
            j2 = (j + 1) % sides
            corners = [(rings[i][j], j, 0), (rings[i][j2], j + 1, 0), (rings[k][j2], j + 1, 1), (rings[k][j], j, 1)]
            if r0 < 1e-6:
                corners.pop(1)
            elif r1 < 1e-6:
                corners.pop(2)
            faces.append(tuple(c[0] for c in corners))
            if flat:
                uvs.append([points[c[0]][:2] for c in corners])
            else:
                uvs.append([(TAU * c[1] / sides * widest, length[i + c[2]]) for c in corners])
    return points, faces, uvs


def sweep_shape(path, radii, sides, loop):
    n = len(path)
    tangents = []
    for i in range(n):
        ahead = path[(i + 1) % n] if loop else path[min(i + 1, n - 1)]
        behind = path[i - 1] if loop else path[max(i - 1, 0)]
        t = ahead - behind
        tangents.append(t.normalized() if t.length > 1e-9 else Vector((0, 0, 1)))
    normal = tangents[0].orthogonal().normalized()
    points, faces, uvs, length = [], [], [], [0.0]
    for i, p in enumerate(path):
        normal = normal - tangents[i] * normal.dot(tangents[i])
        normal = normal.normalized() if normal.length > 1e-9 else tangents[i].orthogonal().normalized()
        other = tangents[i].cross(normal)
        for j in range(sides):
            a = TAU * j / sides
            points.append(tuple(p + (normal * math.cos(a) + other * math.sin(a)) * radii[i]))
        length.append(length[-1] + (path[(i + 1) % n] - p).length)
    wide = max(radii)
    for i in range(n if loop else n - 1):
        a, b = i * sides, ((i + 1) % n) * sides
        for j in range(sides):
            j2 = (j + 1) % sides
            faces.append((a + j, a + j2, b + j2, b + j))
            u0, u1 = TAU * j / sides * wide, TAU * (j + 1) / sides * wide
            uvs.append([(u0, length[i]), (u1, length[i]), (u1, length[i + 1]), (u0, length[i + 1])])
    if not loop:
        ends = [tuple(reversed(range(sides))), tuple(range((n - 1) * sides, n * sides))]
        faces += ends
        uvs += [[(points[v][0], points[v][2]) for v in end] for end in ends]
    return points, faces, uvs


@functools.lru_cache(maxsize=64)
def text_shape(body, size, depth, smoothness):
    """Solid letters lying in the XY plane, centred, extruded along Z."""
    curve = bpy.data.curves.new("Text", "FONT")
    curve.body, curve.size, curve.extrude = body, size, depth / 2
    curve.align_x, curve.align_y = "CENTER", "CENTER"
    curve.resolution_u = smoothness
    obj = bpy.data.objects.new("Text", curve)
    bpy.context.scene.collection.objects.link(obj)
    bpy.context.view_layer.update()
    mesh = bpy.data.meshes.new_from_object(obj.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    # Fronts and walls come as separate sheets: weld them.
    points, index = [], {}
    for v in mesh.vertices:
        index.setdefault(tuple(round(c, 5) for c in v.co), len(index))
    points = list(index)
    corner = [index[tuple(round(c, 5) for c in v.co)] for v in mesh.vertices]
    faces = [tuple(corner[v] for v in p.vertices) for p in mesh.polygons]
    faces = [f for f in faces if len(set(f)) == len(f)]
    bpy.data.objects.remove(obj)
    bpy.data.meshes.remove(mesh)
    middle = (max(p[1] for p in points) + min(p[1] for p in points)) / 2
    points = [(x, y - middle, z) for x, y, z in points]
    return points, faces, _box_uvs(points, faces)
