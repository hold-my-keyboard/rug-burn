# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Geometry collector for the two buggies: hundreds of small solids become one mesh per node.

Every solid is a `Piece` with its own exact normals and UVs in centimetres. Nothing is decimated: a level of
detail is made by running the same build code again with coarser `Detail` settings.
"""

import math

import bpy
import numpy as np
from mathutils import Matrix
from mathutils.geometry import tessellate_polygon

import toylib as tk

from . import curves
from .curves import TAU, unit


class Detail:
    """How finely things are made at one level of detail."""

    def __init__(self, level, error, bend, rim, cell, bolts, trinkets):
        self.level = level
        self.error = error  # how far a round thing may be off from round, in centimetres
        self.bend = bend  # radians per step in a bent tube
        self.rim = rim  # most steps of a rounded edge
        self.cell = cell  # longest side of a panel's triangles
        self.bolts = bolts  # 2 = heads with washers, 1 = plain heads, 0 = none
        self.trinkets = trinkets  # brackets, clips, cables

    def sides(self, radius, least=3):
        """Corners a circle of this radius needs."""
        n = math.pi / math.acos(1 - min(self.error / max(radius, 1e-6), 0.65))
        return int(min(max(math.ceil(n), least), 72))

    def rounding(self, edge):
        """Steps an edge of this radius needs. 0 = leave it sharp."""
        if not self.rim or edge < self.error * 2:
            return 0
        steps = math.pi / 4 / math.acos(1 - min(self.error * 1.2 / edge, 0.3))
        return int(min(max(math.ceil(steps), 1), self.rim))


DETAIL = [
    Detail(0, 0.0023, math.radians(15), 2, 0.18, 2, True),
    Detail(1, 0.0055, math.radians(24), 1, 0.35, 1, True),
    Detail(2, 0.0120, math.radians(40), 0, 0.7, 0, False),
    Detail(3, 0.0550, math.radians(90), 0, 2.0, 0, False),
]
_now = [DETAIL[0]]

# Radius of the thinnest wire: anything thinner flickers in the ray-traced picture.
THINNEST = 0.0152


def detail():
    return _now[0]


def set_level(level):
    _now[0] = DETAIL[level]


def axis_matrix(at, axis, up=None):
    """A transform that puts local +Z along `axis` at the point `at`. `up` steers where local +Y goes."""
    z = unit(np.asarray(axis, dtype=float))
    hint = np.asarray(up if up is not None else (0, 0, 1), dtype=float)
    if abs(unit(hint) @ z) > 0.98:
        hint = np.array((0.0, 1.0, 0.0)) if abs(z[1]) < 0.9 else np.array((1.0, 0.0, 0.0))
    x = unit(np.cross(hint, z))
    y = np.cross(z, x)
    m = np.eye(4)
    m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = x, y, z, at
    return m


def place(at=(0, 0, 0), rx=0.0, ry=0.0, rz=0.0):
    """Move, after turning by degrees about X, then Y, then Z."""
    m = Matrix.Translation(at) @ Matrix.Rotation(math.radians(rz), 4, "Z")
    m = m @ Matrix.Rotation(math.radians(ry), 4, "Y") @ Matrix.Rotation(math.radians(rx), 4, "X")
    return np.array(m)


def apply(m, points):
    points = np.asarray(points, dtype=float)
    return points @ m[:3, :3].T + m[:3, 3]


def front_plane(y):
    """Puts a flat (x, z) outline upright across the car at y, facing backwards."""
    m = np.eye(4)
    m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = (1, 0, 0), (0, 0, 1), (0, -1, 0), (0, y, 0)
    return m


def side_plane(x):
    """Puts a flat (y, z) outline upright along the car at x, facing right."""
    m = np.eye(4)
    m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = (0, 1, 0), (0, 0, 1), (1, 0, 0), (x, 0, 0)
    return m


class Piece:
    """One solid. `faces` index into `pos`; `nrm` and `uv` have one row per face corner, in face order."""

    __slots__ = ("pos", "faces", "mat", "nrm", "uv")

    def __init__(self, pos, faces, mat, nrm, uv):
        self.pos, self.faces, self.mat, self.nrm, self.uv = pos, faces, mat, nrm, uv

    def moved(self, m):
        normal_matrix = np.linalg.inv(m[:3, :3]).T
        out = Piece(apply(m, self.pos), self.faces, self.mat, unit(self.nrm @ normal_matrix.T), self.uv)
        if np.linalg.det(m[:3, :3]) < 0:
            order, start = [], 0
            for f in self.faces:
                order.extend(range(start + len(f) - 1, start - 1, -1))
                start += len(f)
            out.faces = [f[::-1] for f in self.faces]
            out.nrm, out.uv = out.nrm[order], out.uv[order]
        return out


def corner_arrays(pos, faces):
    """Flat corner lists plus the area vector of every face."""
    sizes = np.array([len(f) for f in faces])
    verts = np.fromiter((i for f in faces for i in f), dtype=np.int64, count=int(sizes.sum()))
    face_of = np.repeat(np.arange(len(faces)), sizes)
    start = np.concatenate([[0], np.cumsum(sizes)[:-1]])
    following = np.arange(len(verts)) + 1
    following[start + sizes - 1] = start
    origin = pos[verts[start]][face_of]
    cross = np.cross(pos[verts] - origin, pos[verts[following]] - origin)
    areas = np.zeros((len(faces), 3))
    np.add.at(areas, face_of, cross)
    return verts, face_of, areas


def corner_normals(pos, faces, angle):
    """Smooth normals across edges flatter than `angle` degrees, weighted by area, so that big flat faces stay
    flat and the rounding happens in the narrow faces between them."""
    verts, face_of, areas = corner_arrays(pos, faces)
    flat = unit(areas)
    order = np.argsort(verts, kind="stable")
    count = np.bincount(verts, minlength=len(pos))
    first = np.concatenate([[0], np.cumsum(count)[:-1]])
    limit = math.cos(math.radians(angle))
    total = np.zeros((len(verts), 3))
    for k in range(int(count.max())):
        has = count[verts] > k
        other = face_of[order[np.minimum(first[verts] + k, len(verts) - 1)]]
        near = np.einsum("ij,ij->i", flat[other], flat[face_of]) > limit
        total += np.where((has & near)[:, None], areas[other], 0.0)
    return unit(total)


def box_uv(pos, faces):
    """Centimetre UVs by looking at every face from its main direction."""
    verts, face_of, areas = corner_arrays(pos, faces)
    axis = np.argmax(np.abs(areas), axis=1)[face_of]
    p = pos[verts]
    u = np.where(axis == 0, p[:, 1], p[:, 0])
    v = np.where(axis == 2, p[:, 1], p[:, 2])
    return np.stack([u, v], 1)


class Mesher:
    """Collects pieces. Shapes take a slot name of `docs/ART.md` and an optional colour."""

    def __init__(self, name="mesh"):
        self.name = name
        self.pieces = []
        self.slots = []

    # ---- bookkeeping -------------------------------------------------------------------------

    def slot(self, slot, color=None):
        key = (slot, color.lower() if color else None)
        if key not in self.slots:
            self.slots.append(key)
        return self.slots.index(key)

    def add(self, pos, faces, slot, color=None, normals=None, uvs=None, angle=47):
        """A closed solid with outward faces. Normals and UVs are made here unless given per corner."""
        pos = np.asarray(pos, dtype=float)
        faces = [tuple(int(i) for i in f) for f in faces]
        if not faces:
            return None
        if normals is None:
            normals = corner_normals(pos, faces, angle)
        if uvs is None:
            uvs = box_uv(pos, faces)
        piece = Piece(pos, faces, self.slot(slot, color), np.asarray(normals, dtype=float), np.asarray(uvs, dtype=float))
        self.pieces.append(piece)
        return piece

    def mark(self):
        """Remember this moment; pass it to `move`, `mirror` or `copies` to treat everything added since."""
        return len(self.pieces)

    def move(self, mark, m):
        self.pieces[mark:] = [p.moved(np.asarray(m, dtype=float)) for p in self.pieces[mark:]]

    def mirror(self, mark):
        """Adds the mirror image across the middle of the car."""
        self.copies(mark, [np.diag([-1.0, 1.0, 1.0, 1.0])])

    def copies(self, mark, matrices):
        fresh = self.pieces[mark:]
        for m in matrices:
            self.pieces.extend(p.moved(np.asarray(m, dtype=float)) for p in fresh)

    def bounds(self):
        points = np.concatenate([p.pos for p in self.pieces])
        return points.min(0), points.max(0)

    def triangles(self):
        return sum(len(f) - 2 for p in self.pieces for f in p.faces)

    # ---- round things ------------------------------------------------------------------------

    def lathe(self, profile, at=(0, 0, 0), axis=(0, 0, 1), slot="BlackPlastic", color=None, closed=False, sides=None,
              angle=47, up=None):
        """A solid of revolution. `profile` is a list of (radius, height); it may start and end off the axis (then the
        ends are closed flat) or be a `closed` loop, which makes a ring."""
        prof = [(max(float(r), 0.0), float(h)) for r, h in profile]
        if detail().level:
            prof = [tuple(p) for p in curves.thinned(prof, detail().error * 0.5, closed, 3 if closed else 2).tolist()]
        ring = prof if closed else [(0.0, prof[0][1]), *prof, (0.0, prof[-1][1])]
        if curves.area(ring) < 0:
            prof.reverse()
        if not closed:
            if prof[0][0] > 1e-6:
                prof.insert(0, (0.0, prof[0][1]))
            if prof[-1][0] > 1e-6:
                prof.append((0.0, prof[-1][1]))
        prof = np.array(prof)
        n = sides or detail().sides(prof[:, 0].max(), 5)
        following = np.roll(prof, -1, 0) if closed else prof[1:]
        seg = following - prof[: len(following)]
        size = np.linalg.norm(seg, axis=1)
        flat = np.stack([seg[:, 1], -seg[:, 0]], 1) / np.maximum(size, 1e-12)[:, None]
        limit = math.cos(math.radians(angle))
        m = len(following)

        def blended(j, other):
            if (0 <= other < m or closed) and flat[j] @ flat[other % m] > limit:
                return unit(flat[j] * size[j] + flat[other % m] * size[other % m])
            return flat[j]

        turn = TAU * np.arange(n) / n
        cos, sin = np.cos(turn), np.sin(turn)
        pos, index = [], []
        for r, h in prof:
            if r < 1e-6:
                index.append([len(pos)] * n)
                pos.append((0.0, 0.0, h))
            else:
                index.append(list(range(len(pos), len(pos) + n)))
                pos.extend(zip(r * cos, r * sin, [h] * n))
        faces, normals, uvs = [], [], []
        run = np.concatenate([[0], np.cumsum(size)])
        for j in range(m):
            if size[j] < 1e-9:
                continue
            a, b = index[j], index[(j + 1) % len(prof)]
            na, nb = blended(j, j - 1), blended(j, j + 1)
            ra, rb = prof[j][0], prof[(j + 1) % len(prof)][0]
            if max(ra, rb) < 1e-6:
                continue
            lying = abs(flat[j][1]) > 0.75
            wide = max(ra, rb)
            for i in range(n):
                k = (i + 1) % n
                corners = [(a[i], na, i, ra, run[j]), (a[k], na, i + 1, ra, run[j]), (b[k], nb, i + 1, rb, run[j + 1]), (b[i], nb, i, rb, run[j + 1])]
                if ra < 1e-6:
                    corners = [corners[0], corners[2], corners[3]]
                elif rb < 1e-6:
                    corners = corners[:3]
                faces.append(tuple(c[0] for c in corners))
                for _, normal, step, r, along in corners:
                    c, s = cos[step % n], sin[step % n]
                    normals.append((normal[0] * c, normal[0] * s, normal[1]))
                    uvs.append((r * c, r * s) if lying else (TAU * step / n * wide, along))
        m4 = axis_matrix(at, axis, up)
        piece = self.add(pos, faces, slot, color, normals, uvs)
        if piece is None:
            return None  # thinner than this level can show
        self.pieces[-1] = piece.moved(m4)
        return self.pieces[-1]

    def rod(self, a, b, radius, slot="BrushedSteel", color=None, radius2=None, edge=0.0, sides=None):
        """A straight round bar, with rounded ends if `edge` is set."""
        a, b = np.asarray(a, dtype=float), np.asarray(b, dtype=float)
        length = float(np.linalg.norm(b - a))
        r2 = radius if radius2 is None else radius2
        e = min(edge, radius * 0.9, length * 0.45)
        profile = [(radius - e, 0), *([(radius, e), (r2, length - e)] if e else [(r2, length)]), *([(r2 - e, length)] if e else [])]
        return self.lathe(profile, a, b - a, slot, color, sides=sides)

    def ball(self, at, radius, slot="BrushedSteel", color=None, squash=1.0, axis=(0, 0, 1)):
        steps = max(3, detail().sides(radius, 6) // 2)
        arc = [(radius * math.sin(math.pi * k / steps), -radius * squash * math.cos(math.pi * k / steps)) for k in range(steps + 1)]
        return self.lathe(arc, at, axis, slot, color, angle=80)

    def ring(self, at, axis, radius, wire, slot="Chrome", color=None):
        """A torus."""
        n = detail().sides(wire, 4)
        loop = [(radius + wire * math.cos(TAU * k / n), wire * math.sin(TAU * k / n)) for k in range(n)]
        return self.lathe(loop, at, axis, slot, color, closed=True, angle=100)

    def pipe(self, path, radius, slot, color=None, sides=None, closed=False, ends=("flat", "flat"), up=None):
        """A round tube along a finished path. `radius` is one number or one per point. Ends: "flat", "round" or
        None for an end that is hidden inside something else."""
        radius = np.maximum(radius, THINNEST)
        path = np.asarray(path, dtype=float)
        n = len(path)
        r = np.full(n, float(radius)) if np.isscalar(radius) else np.asarray(radius, dtype=float)
        sides = sides or detail().sides(float(r.max()))
        t, nrm, bi = curves.frames(path, closed, up)
        angle = TAU * np.arange(sides) / sides
        out = np.cos(angle)[None, :, None] * nrm[:, None] + np.sin(angle)[None, :, None] * bi[:, None]
        slope = np.gradient(r, curves.lengths(path) + np.arange(n) * 1e-9) if not np.isscalar(radius) else np.zeros(n)
        tilt = unit(out - np.clip(slope, -2, 2)[:, None, None] * t[:, None])
        pos = (path[:, None] + out * r[:, None, None]).reshape(-1, 3)
        along = np.concatenate([curves.lengths(path), [0]])
        faces, normals, uvs = [], [], []
        wide = float(r.max())
        for k in range(n if closed else n - 1):
            q = (k + 1) % n
            end = along[k + 1] if k + 1 < n else along[k] + np.linalg.norm(path[q] - path[k])
            for i in range(sides):
                j = (i + 1) % sides
                faces.append((k * sides + i, k * sides + j, q * sides + j, q * sides + i))
                normals += [tilt[k, i], tilt[k, j], tilt[q, j], tilt[q, i]]
                u0, u1 = angle[i] * wide, (angle[i] + TAU / sides) * wide
                uvs += [(u0, along[k]), (u1, along[k]), (u1, end), (u0, end)]
        extra = []
        if not closed:
            for which, k, sign in ((ends[0], 0, -1), (ends[1], n - 1, 1)):
                rim = [k * sides + i for i in range(sides)]
                if which == "round" and detail().level < 2:
                    # A low dome in two steps.
                    last, base = rim, t[k] * sign
                    for scale, lift in ((0.8, 0.45), (0.42, 0.72)):
                        start = len(pos) + len(extra)
                        extra += list(path[k] + out[k] * r[k] * scale + base * r[k] * lift)
                        now = list(range(start, start + sides))
                        ahead = unit(out[k] * scale + base * lift)
                        behind = unit(out[k] * (1.0 if last is rim else 0.8) + base * (0.0 if last is rim else 0.45))
                        for i in range(sides):
                            j = (i + 1) % sides
                            quad = [(last[i], behind[i]), (last[j], behind[j]), (now[j], ahead[j]), (now[i], ahead[i])]
                            quad = quad if sign > 0 else quad[::-1]
                            faces.append(tuple(c[0] for c in quad))
                            normals += [c[1] for c in quad]
                            uvs += [(0.0, 0.0)] * 4
                        last = now
                    faces.append(tuple(last if sign > 0 else last[::-1]))
                else:
                    faces.append(tuple(rim if sign > 0 else rim[::-1]))
                normals += [t[k] * sign] * sides
                uvs += [(wide * math.cos(a), wide * math.sin(a)) for a in angle]
        if extra:
            pos = np.concatenate([pos, np.array(extra)])
        return self.add(pos, faces, slot, color, normals, uvs)

    def tube(self, points, radius, slot="TrimPaint", color=None, bend=None, weld=(0, 0), ends=("flat", "flat"), sides=None):
        """A bent tube through corner points. `weld` puts a bead at an end that meets something else."""
        path = curves.bent(points, bend if bend is not None else radius * 3, detail().bend)
        piece = self.pipe(path, radius, slot, color, sides, ends=ends)
        if detail().level == 0:
            for wanted, end, inner in ((weld[0], path[0], path[1]), (weld[1], path[-1], path[-2])):
                if wanted:
                    direction = unit(inner - end)
                    self.weld(end + direction * wanted, direction, radius, slot, color)
        return piece

    def weld(self, at, axis, radius, slot, color=None):
        """The scalloped bead of a welded joint: a low uneven collar around a tube, open towards the inside."""
        n = detail().sides(radius) + 1
        angle = TAU * np.arange(n) / n
        wave = 1.16 + 0.05 * (np.arange(n) % 2)
        rings = [(np.full(n, 0.97), -0.3), (wave, 0.0), (np.full(n, 0.97), 0.3)]
        pos = np.concatenate([np.stack([r * radius * np.cos(angle), r * radius * np.sin(angle), np.full(n, z * radius)], 1) for r, z in rings])
        faces = [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for k in range(2) for i in range(n)]
        normals = [unit((math.cos(angle[v % n]), math.sin(angle[v % n]), (-0.8, 0.0, 0.8)[v // n])) for f in faces for v in f]
        piece = self.add(pos, faces, slot, color, normals)
        self.pieces[-1] = piece.moved(axis_matrix(at, axis))

    def spring(self, a, b, radius, wire, turns, slot="ColorPlastic", color=None, ends=0.75):
        """A coil spring with closed ends. Far away it is a plain tube of the same colour."""
        if detail().level == 3:
            self.rod(a, b, radius * 0.8, slot, color, sides=5)
            return
        per_turn = (14, 10, 7, 5)[detail().level]
        sides = (6, 5, 3, 3)[detail().level]
        self.pipe(curves.helix(a, b, radius, turns, per_turn, ends), wire, slot, color, sides)

    # ---- flat things -------------------------------------------------------------------------

    def plate(self, outline, thickness, m=None, slot="BlackPlastic", color=None, holes=(), edge=0.012, angle=47):
        """A flat outline (x, y) with a thickness along local Z, centred on z = 0, with rounded edges and holes."""
        d = detail()
        loops = [np.asarray(outline, dtype=float), *[np.asarray(h, dtype=float) for h in holes]]
        loops = loops[:1] + [h for h in loops[1:] if np.ptp(h, axis=0).max() > 3.3 * d.error]
        loops = [curves.thinned(loop, d.error * 0.6) for loop in loops]
        for k, loop in enumerate(loops):
            if (curves.area(loop) < 0) == (k == 0):
                loops[k] = loop[::-1]
        edge = min(edge, thickness * 0.49)
        rim = d.rounding(edge)
        half = thickness / 2
        # Rings of every loop from the bottom face, around the edge, to the top face.
        steps = [(edge * (1 - math.sin(a)), -half + edge * (1 - math.cos(a))) for a in np.linspace(0, math.pi / 2, rim + 1)] if rim else [(0.0, -half)]
        steps += [(x, -z) for x, z in reversed(steps)]
        pos, faces = [], []
        flat = [np.asarray(curves.inset(loop, steps[0][0])) for loop in loops]
        for loop in loops:
            base, n = len(pos), len(loop)
            for shrink, z in steps:
                ring = curves.inset(loop, shrink) if shrink else loop
                pos.extend((x, y, z) for x, y in ring)
            for s in range(len(steps) - 1):
                for i in range(n):
                    j = (i + 1) % n
                    faces.append((base + s * n + i, base + s * n + j, base + (s + 1) * n + j, base + (s + 1) * n + i))
        # The two faces share the vertices of the first and last ring.
        lower, upper, base = [], [], 0
        for loop in loops:
            n = len(loop)
            lower += range(base, base + n)
            upper += range(base + (len(steps) - 1) * n, base + len(steps) * n)
            base += len(steps) * n
        if len(loops) == 1 and _convex(loops[0]):
            faces += [tuple(lower[::-1]), tuple(upper)]
        else:
            from mathutils import Vector

            for a, b, c in tessellate_polygon([[Vector((x, y, 0)) for x, y in loop] for loop in flat]):
                pa, pb, pc = (pos[lower[i]] for i in (a, b, c))
                if (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pc[0] - pa[0]) * (pb[1] - pa[1]) < 0:
                    b, c = c, b
                faces += [(lower[a], lower[c], lower[b]), (upper[a], upper[b], upper[c])]
        piece = self.add(pos, faces, slot, color, angle=angle)
        if m is not None:
            self.pieces[-1] = piece.moved(np.asarray(m, dtype=float))
        return self.pieces[-1]

    def box(self, size, at=(0, 0, 0), slot="BlackPlastic", color=None, round=0.03, turn=(0, 0, 0), m=None):
        """A block with rounded edges. `turn` is degrees about X, Y, Z."""
        w, l, h = size
        r = min(round, w * 0.49, l * 0.49, h * 0.49)
        steps = detail().rounding(r)
        outline = curves.rect(w, l, r, step=math.pi / 2 / steps + 1e-6) if steps else curves.rect(w, l)
        base = place(at, *turn)
        return self.plate(outline, h, base if m is None else np.asarray(m) @ base, slot, color, edge=r)

    def loft(self, sections, slot="BlackPlastic", color=None, caps=True, angle=47):
        """Skins a list of closed cross-sections with equal numbers of points."""
        rings = [np.asarray(s, dtype=float) for s in sections]
        n = len(rings[0])
        pos = np.concatenate(rings)
        faces = []
        for k in range(len(rings) - 1):
            for i in range(n):
                j = (i + 1) % n
                faces.append((k * n + i, k * n + j, (k + 1) * n + j, (k + 1) * n + i))
        if caps:
            faces += [tuple(range(n - 1, -1, -1)), tuple(range((len(rings) - 1) * n, len(rings) * n))]
        # Turn everything round if the first cap looks into the body.
        centre0, centre1 = rings[0].mean(0), rings[-1].mean(0)
        first = rings[0] - centre0
        spin = np.cross(first, np.roll(first, -1, 0)).sum(0)
        if spin @ (centre1 - centre0) < 0:
            faces = [f[::-1] for f in faces]
        return self.add(pos, faces, slot, color, angle=angle)

    def sweep(self, outline, path, slot="BlackPlastic", color=None, closed=False, up=None, angle=47):
        """A flat outline (along normal, along binormal) carried along a path: straps, belts, seals, ribs."""
        path = np.asarray(path, dtype=float)
        shape = np.asarray(outline, dtype=float)
        if curves.area(shape) < 0:
            shape = shape[::-1]
        _, nrm, bi = curves.frames(path, closed, up)
        rings = path[:, None] + shape[None, :, :1] * nrm[:, None] + shape[None, :, 1:] * bi[:, None]
        n, k = len(shape), len(path)
        faces = []
        for s in range(k if closed else k - 1):
            q = (s + 1) % k
            faces += [(s * n + i, s * n + (i + 1) % n, q * n + (i + 1) % n, q * n + i) for i in range(n)]
        if not closed:
            faces += [tuple(range(n - 1, -1, -1)), tuple(range((k - 1) * n, k * n))]
        return self.add(rings.reshape(-1, 3), faces, slot, color, angle=angle)

    def text(self, body, size, depth, m, slot="ZincAlloy", color=None):
        """Raised letters in the plane of `m`, centred. Only at the finest level."""
        if detail().level > 0:
            return
        curve = bpy.data.curves.new("text", "FONT")
        curve.body, curve.size, curve.extrude = body, size, depth / 2
        curve.font = _font()
        curve.resolution_u = 2
        curve.align_x, curve.align_y = "CENTER", "CENTER"
        obj = bpy.data.objects.new("text", curve)
        bpy.context.scene.collection.objects.link(obj)
        obj = tk.to_mesh(obj)
        self.take(obj, slot, color, m)

    def take(self, obj, slot, color=None, m=None, angle=47):
        """Moves the mesh of a Blender object into this node."""
        mesh = obj.data
        pos = np.array([v.co for v in mesh.vertices]).reshape(-1, 3)
        faces = [tuple(p.vertices) for p in mesh.polygons]
        bpy.data.objects.remove(obj)
        bpy.data.meshes.remove(mesh)
        piece = self.add(pos, faces, slot, color, angle=angle)
        if m is not None:
            self.pieces[-1] = piece.moved(np.asarray(m, dtype=float))

    # ---- output ------------------------------------------------------------------------------

    def thin_out(self):
        """Drops pieces that are too small to see at this level, but never the last one of a material."""
        d = detail()
        if d.level < 2:
            return
        size = [float(np.ptp(p.pos, axis=0).max()) for p in self.pieces]
        biggest = {}
        for k, piece in enumerate(self.pieces):
            if size[k] > size[biggest.get(piece.mat, k)] or piece.mat not in biggest:
                biggest[piece.mat] = k
        self.pieces = [p for k, p in enumerate(self.pieces) if size[k] > 3.0 * d.error or k in biggest.values()]

    def keep_slot(self, slot, color, at):
        """A speck of a material that this level no longer shows: without it the game would keep drawing the finer mesh."""
        speck = np.array([(0, 0, 0), (1e-3, 0, 0), (0, 1e-3, 0)]) + at
        self.add(speck, [(0, 1, 2)], slot, color)

    def build(self, name, frame):
        """Makes the Blender object. `frame` is the node's transform; the mesh is stored relative to it."""
        inverse = np.linalg.inv(np.asarray(frame, dtype=float))
        pieces = [p.moved(inverse) for p in self.pieces]
        offsets = np.cumsum([0] + [len(p.pos) for p in pieces])
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(
            np.concatenate([p.pos for p in pieces]).tolist(), [],
            [tuple(int(i + o) for i in f) for p, o in zip(pieces, offsets) for f in p.faces],
        )
        mesh.polygons.foreach_set("material_index", np.concatenate([[p.mat] * len(p.faces) for p in pieces]).astype(np.int32))
        mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), dtype=bool))
        layer = mesh.uv_layers.new(name="UVMap")
        layer.data.foreach_set("uv", np.concatenate([p.uv for p in pieces]).astype(np.float32).ravel())
        for slot, color in self.slots:
            mesh.materials.append(tk.material(slot, color))
        mesh.normals_split_custom_set(np.concatenate([p.nrm for p in pieces]).tolist())
        obj = tk.add_object(name, mesh)
        obj.matrix_world = Matrix(np.asarray(frame).tolist())
        return obj


def _convex(loop):
    a, b = np.roll(loop, -1, 0) - loop, np.roll(loop, -2, 0) - np.roll(loop, -1, 0)
    return bool(np.all(a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0] > -1e-9))


def _font():
    path = tk.os.path.join(tk.ROOT, "assets", "fonts", "NotoSans-Bold.ttf")
    return next((f for f in bpy.data.fonts if f.filepath == path), None) or bpy.data.fonts.load(path)
