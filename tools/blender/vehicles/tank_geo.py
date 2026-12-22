# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Geometry of the two tanks as plain arrays with exact normals: pieces, primitives and placing.

A `Piece` is a closed solid: vertices, faces, and one normal per face corner. Normals are worked out here,
not by Blender, because glossy paint shows every wrong one: large faces win over the small faces of their
rounded edges (what modellers call weighted normals), and pressed sheets (`tank_surf.panel`) bring normals
straight from their surface function.

Axes are Blender's: +Y forward, +Z up, +X right. 1 unit = 1 cm.
"""

import math

import bmesh
import numpy as np
from mathutils import Euler, Matrix, Vector

TAU = math.tau


class Piece:
    """Vertices (n x 3), face corners in one flat list, corners per face, and a normal per corner. `grain` is
    the direction of the wood grain, for pieces that need one."""

    __slots__ = ("v", "loops", "sizes", "n", "grain")

    def __init__(self, v, loops, sizes, n, grain=None):
        self.v = np.asarray(v, dtype=float).reshape(-1, 3)
        self.loops = np.asarray(loops, dtype=np.int64)
        self.sizes = np.asarray(sizes, dtype=np.int64)
        self.n = np.asarray(n, dtype=float).reshape(-1, 3)
        self.grain = grain

    def starts(self):
        return np.concatenate(([0], np.cumsum(self.sizes)[:-1])) if len(self.sizes) else np.zeros(0, dtype=np.int64)

    def triangles(self):
        return int((self.sizes - 2).sum())

    def bounds(self):
        return self.v.min(axis=0), self.v.max(axis=0)

    def moved(self, m):
        """A copy moved by a 4x4 matrix. Mirroring matrices turn the faces round, so they stay outward."""
        a = np.array(m, dtype=float)
        linear = a[:3, :3]
        v = self.v @ linear.T + a[:3, 3]
        n = unit(self.n @ np.linalg.inv(linear))
        loops = self.loops
        if np.linalg.det(linear) < 0:
            start = np.repeat(self.starts(), self.sizes)
            size = np.repeat(self.sizes, self.sizes)
            turned = 2 * start + size - 1 - np.arange(len(loops))
            loops, n = loops[turned], n[turned]
        grain = None if self.grain is None else unit((linear @ np.asarray(self.grain, dtype=float))[None])[0]
        return Piece(v, loops, self.sizes, n, grain)

    def at(self, x, y=None, z=None):
        """A copy moved by a vector."""
        offset = x if y is None else (x, y, z)
        return Piece(self.v + np.asarray(offset, dtype=float), self.loops, self.sizes, self.n, self.grain)

    def mirrored(self):
        """The mirror image across the middle plane x = 0."""
        return self.moved(np.diag((-1.0, 1.0, 1.0, 1.0)))

    def along(self, direction):
        """The same piece with wood grain along `direction`."""
        self.grain = np.asarray(direction, dtype=float)
        return self


def join(pieces):
    """Several pieces as one."""
    pieces = [p for p in pieces if p is not None and len(p.sizes)]
    offsets = np.cumsum([0] + [len(p.v) for p in pieces[:-1]])
    return Piece(
        np.concatenate([p.v for p in pieces]),
        np.concatenate([p.loops + o for p, o in zip(pieces, offsets)]),
        np.concatenate([p.sizes for p in pieces]),
        np.concatenate([p.n for p in pieces]),
        pieces[0].grain,
    )


def unit(a):
    """Rows of `a` with length 1."""
    a = np.asarray(a, dtype=float)
    length = np.linalg.norm(a, axis=-1, keepdims=True)
    return a / np.where(length < 1e-12, 1.0, length)


# ---------------------------------------------------------------------------------------------
# Normals


def face_vectors(v, loops, sizes):
    """Normal times twice the area of every face, and the face of every corner."""
    starts = np.concatenate(([0], np.cumsum(sizes)[:-1]))
    face_of = np.repeat(np.arange(len(sizes)), sizes)
    following = np.arange(len(loops)) + 1
    following[starts + sizes - 1] = starts
    origin = v[loops[starts]][face_of]
    cross = np.cross(v[loops] - origin, v[loops[following]] - origin)
    out = np.zeros((len(sizes), 3))
    np.add.at(out, face_of, cross)
    return out, face_of, starts, following


def soft_normals(v, loops, sizes, angle=40.0):
    """One normal per corner. Faces that meet at less than `angle` degrees share it, weighted by area."""
    vectors, face_of, starts, following = face_vectors(v, loops, sizes)
    normals = unit(vectors)
    before = np.arange(len(loops)) - 1
    before[starts] = starts + sizes - 1
    here = v[loops]
    a, b = unit(v[loops[following]] - here), unit(v[loops[before]] - here)
    corner = np.arccos(np.clip((a * b).sum(axis=1), -1.0, 1.0))
    weight = corner * np.linalg.norm(vectors, axis=1)[face_of]

    # Corners of the same vertex belong together when a smooth edge connects their faces.
    parent = list(range(len(loops)))

    def root(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    ends = loops[following]
    low, high = np.minimum(loops, ends), np.maximum(loops, ends)
    order = np.lexsort((high, low))
    same = (low[order][1:] == low[order][:-1]) & (high[order][1:] == high[order][:-1])
    first, second = order[:-1][same], order[1:][same]
    smooth = (normals[face_of[first]] * normals[face_of[second]]).sum(axis=1) > math.cos(math.radians(angle))
    for i, j in zip(first[smooth].tolist(), second[smooth].tolist()):
        fi, fj = int(following[i]), int(following[j])
        pairs = ((i, fj), (fi, j)) if loops[i] == loops[fj] else ((i, j), (fi, fj))
        for p, q in pairs:
            parent[root(p)] = root(q)
    group = np.fromiter((root(i) for i in range(len(loops))), dtype=np.int64, count=len(loops))
    total = np.zeros((len(loops), 3))
    np.add.at(total, group, normals[face_of] * weight[:, None])
    return unit(total[group])


def volume(v, loops, sizes):
    """Signed volume; positive if the faces look outward."""
    vectors, face_of, starts, _ = face_vectors(v, loops, sizes)
    return float((v[loops[starts]] * vectors).sum() / 6.0)


def solid(v, faces, angle=40.0, outward=True):
    """A piece from vertices and faces (lists of vertex indices), with soft normals. A closed solid built
    inside out is turned round."""
    v = np.asarray([tuple(p) for p in v] if not isinstance(v, np.ndarray) else v, dtype=float)
    sizes = np.fromiter((len(f) for f in faces), dtype=np.int64, count=len(faces))
    loops = np.fromiter((i for f in faces for i in f), dtype=np.int64, count=int(sizes.sum()))
    if outward and volume(v, loops, sizes) < 0:
        start = np.repeat(np.concatenate(([0], np.cumsum(sizes)[:-1])), sizes)
        loops = loops[2 * start + np.repeat(sizes, sizes) - 1 - np.arange(len(loops))]
    return Piece(v, loops, sizes, soft_normals(v, loops, sizes, angle))


def from_bmesh(bm, angle=40.0):
    """Turns a bmesh into a piece and frees it."""
    bm.verts.index_update()
    v = np.array([v.co for v in bm.verts], dtype=float)
    faces = [[c.index for c in f.verts] for f in bm.faces]
    bm.free()
    return solid(v, faces, angle)


def from_mesh(mesh, angle=40.0):
    v = np.empty(len(mesh.vertices) * 3)
    mesh.vertices.foreach_get("co", v)
    return solid(v.reshape(-1, 3), [list(p.vertices) for p in mesh.polygons], angle)


# ---------------------------------------------------------------------------------------------
# Placing


def matrix(at=(0, 0, 0), rot=(0, 0, 0), scale=1.0):
    """Turned by Euler angles in degrees, then moved."""
    turn = Euler([math.radians(a) for a in rot]).to_matrix().to_4x4()
    s = (scale,) * 3 if isinstance(scale, (int, float)) else scale
    return Matrix.Translation(Vector(at)) @ turn @ Matrix.Diagonal((*s, 1.0))


def facing(at, direction, up=(0, 0, 1), spin=0.0):
    """Puts local +Z along `direction` at the point `at`; local +Y points towards `up` as far as it can."""
    z = Vector(direction).normalized()
    hint = Vector(up)
    if abs(z.dot(hint.normalized())) > 0.999:
        hint = Vector((0, 1, 0)) if abs(z.y) < 0.9 else Vector((0, 0, 1))
    x = hint.cross(z).normalized()
    m = Matrix((x, z.cross(x), z)).transposed().to_4x4()
    m.translation = Vector(at)
    return m @ Matrix.Rotation(math.radians(spin), 4, "Z") if spin else m


def copies(piece, matrices):
    """One piece made of many placed copies: rivets, bolts, links."""
    return join([piece.moved(m) for m in matrices])


# ---------------------------------------------------------------------------------------------
# Primitives


def quads(rows, cols, wrap_rows=False, wrap_cols=True, base=0):
    """Faces of a grid of `rows` x `cols` vertices."""
    out = []
    for i in range(rows if wrap_rows else rows - 1):
        a, b = base + i * cols, base + ((i + 1) % rows) * cols
        for j in range(cols if wrap_cols else cols - 1):
            k = (j + 1) % cols
            out.append((a + j, a + k, b + k, b + j))
    return out


def loft(rings, caps=(True, True), loop=False, angle=40.0):
    """Skins cross-sections of the same number of points. `loop` joins the last to the first."""
    v = np.asarray(rings, dtype=float)
    rows, cols = v.shape[:2]
    faces = quads(rows, cols, wrap_rows=loop)
    if not loop:
        if caps[0]:
            faces.append(tuple(range(cols - 1, -1, -1)))
        if caps[1]:
            faces.append(tuple(range((rows - 1) * cols, rows * cols)))
    return solid(v.reshape(-1, 3), faces, angle)


def circle(radius, sides, turn=0.0):
    a = turn + TAU * np.arange(sides) / sides
    return np.stack((radius * np.cos(a), radius * np.sin(a)), axis=1)


def lathe(profile, sides=32, loop=False, angle=40.0):
    """Turns (radius, z) points around Z. Radius 0 is a single point in the middle. With `loop` the profile is
    a closed section (a ring)."""
    v, rows = [], []
    around = circle(1.0, sides)
    for r, z in profile:
        rows.append((len(v), r > 1e-6))
        if r > 1e-6:
            v += [(r * c, r * s, z) for c, s in around]
        else:
            v.append((0.0, 0.0, z))
    faces = []
    pairs = list(zip(rows, rows[1:])) + ([(rows[-1], rows[0])] if loop else [])
    for (a, wide_a), (b, wide_b) in pairs:
        for i in range(sides):
            j = (i + 1) % sides
            if wide_a and wide_b:
                faces.append((a + i, a + j, b + j, b + i))
            elif wide_a:
                faces.append((a + i, a + j, b))
            elif wide_b:
                faces.append((a, b + j, b + i))
    if not loop:
        first, last = rows[0], rows[-1]
        if first[1]:
            faces.append(tuple(first[0] + i for i in reversed(range(sides))))
        if last[1]:
            faces.append(tuple(last[0] + i for i in range(sides)))
    return solid(v, faces, angle)


def cylinder(radius, depth, sides=24, r=0.0, seg=2, radius2=None):
    """A cylinder or cone along Z, centred, with rounded rims of radius `r`."""
    top = radius if radius2 is None else radius2
    if r <= 0:
        return lathe([(radius, -depth / 2), (top, depth / 2)], sides)
    low, high = [], []
    for k in range(seg + 1):
        a = math.pi / 2 * k / seg
        low.append((radius - r + r * math.sin(a), -depth / 2 + r - r * math.cos(a)))
        high.append((top - r + r * math.cos(a), depth / 2 - r + r * math.sin(a)))
    return lathe(low + high, sides)


def pipe(outer, inner, depth, sides=24, r=0.0, floor=None):
    """A tube along Z with a bore. `floor` closes the bore at that height (a blind hole)."""
    h = depth / 2
    r = min(r, (outer - inner) * 0.45)
    rim_out = [(outer, h - r), (outer - r * 0.3, h - r * 0.3), (outer - r, h)] if r > 0 else [(outer, h)]
    rim_in = [(inner + r, h), (inner + r * 0.3, h - r * 0.3), (inner, h - r)] if r > 0 else [(inner, h)]
    if floor is not None:
        return lathe([(outer, -h)] + rim_out + rim_in + [(inner, floor), (0.0, floor)], sides)
    return lathe([(inner, -h), (outer, -h)] + rim_out + rim_in, sides, loop=True)


def torus(major, minor, sides=32, around=8, squash=1.0):
    """A ring around Z. `squash` flattens it along Z."""
    a = TAU * np.arange(around) / around
    return lathe([(major + minor * math.cos(t), squash * minor * math.sin(t)) for t in a], sides, loop=True, angle=60)


def dome(radius, height, sides=12, rings=3, sink=0.02):
    """A cap standing on z = 0 with its foot sunk by `sink`: rivets, lenses, knobs."""
    profile = [(radius, -sink)]
    for k in range(rings):
        a = math.pi / 2 * k / rings
        profile.append((radius * math.cos(a), height * math.sin(a)))
    return lathe(profile + [(0.0, height)], sides, angle=50)


def box(sx, sy, sz, r=0.0, seg=2):
    """A box, centred, with rounded edges."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=(sx, sy, sz), verts=bm.verts)
    if r > 0:
        r = min(r, 0.49 * min(sx, sy, sz))
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=r, segments=seg, profile=0.5, affect="EDGES", clamp_overlap=True)
    return from_bmesh(bm)


def hull(points, r=0.0, seg=2, sharp=12.0):
    """The convex solid around some points, with rounded edges: wedges, cast blocks."""
    bm = bmesh.new()
    for p in points:
        bm.verts.new(Vector(p))
    made = bmesh.ops.convex_hull(bm, input=bm.verts[:], use_existing_faces=False)
    inner = {g for g in made["geom_interior"] + made["geom_unused"] if isinstance(g, bmesh.types.BMVert)}
    if inner:
        bmesh.ops.delete(bm, geom=list(inner), context="VERTS")
    flat = [e for e in bm.edges if len(e.link_faces) == 2 and e.calc_face_angle(0.0) < 1e-3]
    bmesh.ops.dissolve_edges(bm, edges=flat, use_verts=False)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if r > 0:
        edges = [e for e in bm.edges if e.calc_face_angle(0.0) > math.radians(sharp)]
        bmesh.ops.bevel(bm, geom=edges, offset=r, segments=seg, profile=0.5, affect="EDGES", clamp_overlap=True)
    return from_bmesh(bm)


def offset_poly(poly, d):
    """A closed counter-clockwise outline moved inward by `d` (outward if negative)."""
    p = np.asarray(poly, dtype=float)
    ahead = unit(np.roll(p, -1, axis=0) - p)
    behind = np.roll(ahead, 1, axis=0)
    n1 = np.stack((-behind[:, 1], behind[:, 0]), axis=1)
    n2 = np.stack((-ahead[:, 1], ahead[:, 0]), axis=1)
    middle = unit(n1 + n2)
    stretch = 1.0 / np.clip((middle * n1).sum(axis=1), 0.35, 1.0)
    return p + middle * (d * stretch)[:, None]


def prism(poly, z0, z1, r=0.0, seg=2, r_low=None, angle=40.0):
    """An outline (counter-clockwise x, y points) with height, its upper and lower rims rounded by `r`."""
    p = np.asarray(poly, dtype=float)
    r_low = r if r_low is None else r_low
    rings = []

    def ring(inset, z):
        q = offset_poly(p, inset) if inset > 0 else p
        rings.append(np.column_stack((q, np.full(len(q), z))))

    if r_low > 0:
        for k in range(seg):
            a = math.pi / 2 * k / seg
            ring(r_low - r_low * math.sin(a), z0 + r_low - r_low * math.cos(a))
    ring(0.0, z0 + r_low)
    ring(0.0, z1 - r)
    if r > 0:
        for k in range(1, seg + 1):
            a = math.pi / 2 * k / seg
            ring(r - r * math.cos(a), z1 - r + r * math.sin(a))
    return loft(rings, angle=angle)


def rrect(hx, hy, r, steps=4):
    """A rounded rectangle outline, counter-clockwise, half sizes `hx`, `hy`."""
    r = min(r, hx, hy)
    out = []
    for cx, cy, start in ((hx - r, hy - r, 0), (-hx + r, hy - r, 90), (-hx + r, -hy + r, 180), (hx - r, -hy + r, 270)):
        for k in range(steps + 1):
            a = math.radians(start + 90 * k / steps)
            out.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    return dedupe(out)


def dedupe(poly, gap=1e-6):
    out = []
    for p in poly:
        if not out or math.dist(p, out[-1]) > gap:
            out.append(tuple(p))
    if len(out) > 1 and math.dist(out[0], out[-1]) <= gap:
        out.pop()
    return out


def fillet(points, radius, steps=4, closed=False):
    """A path (2D or 3D) with its corners rounded. `radius` is one number or one per point."""
    pts = [np.asarray(p, dtype=float) for p in points]
    count = len(pts)
    radii = [radius] * count if isinstance(radius, (int, float)) else list(radius)
    out = []
    for i, p in enumerate(pts):
        if not closed and i in (0, count - 1):
            out.append(p)
            continue
        a, b = pts[i - 1] - p, pts[(i + 1) % count] - p
        la, lb = np.linalg.norm(a), np.linalg.norm(b)
        a, b = a / la, b / lb
        turn = math.acos(max(-1.0, min(1.0, float(a @ b))))
        if radii[i] <= 0 or turn > math.pi - 1e-3:
            out.append(p)
            continue
        cut = min(radii[i] / math.tan(turn / 2), 0.49 * la, 0.49 * lb)
        r = cut * math.tan(turn / 2)
        middle = (a + b) / np.linalg.norm(a + b)
        centre = p + middle * (r / math.sin(turn / 2))
        e1, e2 = p + a * cut - centre, p + b * cut - centre
        sweep = math.pi - turn
        n = max(1, math.ceil(steps * sweep / (math.pi / 2)))
        for k in range(n + 1):
            t = k / n
            out.append(centre + (e1 * math.sin((1 - t) * sweep) + e2 * math.sin(t * sweep)) / math.sin(sweep))
    return out


def frames(points, closed=False, up=(0, 0, 1)):
    """Cross-section axes along a path that do not twist. Returns points, first and second axes."""
    p = np.asarray(points, dtype=float)
    if closed:
        t = unit(np.roll(p, -1, axis=0) - np.roll(p, 1, axis=0))
    else:
        t = np.empty_like(p)
        t[1:-1] = p[2:] - p[:-2]
        t[0], t[-1] = p[1] - p[0], p[-1] - p[-2]
        t = unit(t)
    hint = np.asarray(up, dtype=float)
    if abs(t[0] @ hint) > 0.95:
        hint = np.array((1.0, 0.0, 0.0))
    x = unit(np.cross(hint, t[0])[None])[0]
    axes = [x]
    for i in range(1, len(p)):
        x = x - t[i] * (x @ t[i])
        x = x / np.linalg.norm(x)
        axes.append(x)
    first = np.asarray(axes)
    second = np.cross(t, first)
    if closed:
        # Spread the leftover twist over the loop, so that the ends meet.
        x = axes[-1] - t[0] * (axes[-1] @ t[0])
        x = x / np.linalg.norm(x)
        rest = math.atan2(float(x @ second[0]), float(x @ first[0]))
        a = -rest * np.arange(len(p)) / len(p)
        c, s = np.cos(a)[:, None], np.sin(a)[:, None]
        first, second = first * c + second * s, second * c - first * s
    return p, first, second


def sweep(points, section, closed=False, twist=0.0, scale=None, caps=(True, True), up=(0, 0, 1), angle=40.0):
    """Drags a cross-section (counter-clockwise points) along a path. Seen along the path with `up` on top, the
    first number of a section point goes to the left and the second one up. `twist` in degrees over the whole
    length, `scale` one factor per path point."""
    p, first, second = frames(points, closed, up)
    section = np.asarray(section, dtype=float)
    length = np.concatenate(([0.0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))))
    rings = []
    for i in range(len(p)):
        a = math.radians(twist) * length[i] / max(length[-1], 1e-9)
        c, s = math.cos(a), math.sin(a)
        q = section @ np.array(((c, s), (-s, c)))
        if scale is not None:
            q = q * scale[i]
        rings.append(p[i] + q[:, :1] * first[i] + q[:, 1:] * second[i])
    return loft(rings, caps, loop=closed, angle=angle)


def rod(points, radius, sides=10, closed=False, round_ends=False, scale=None):
    """A round bar along a path, optionally with domed ends."""
    pts = [np.asarray(p, dtype=float) for p in points]
    factors = [1.0] * len(pts) if scale is None else list(scale)
    if round_ends and not closed:
        for end, step in ((0, 1), (-1, -1)):
            tip = pts[end]
            out = tip - pts[end + step]
            out = out / np.linalg.norm(out)
            cap = [(tip + out * radius * math.sin(a), math.cos(a)) for a in (0.6, 1.1, 1.45)]
            if end == 0:
                pts = [c[0] for c in reversed(cap)] + pts
                factors = [c[1] for c in reversed(cap)] + factors
            else:
                pts = pts + [c[0] for c in cap]
                factors = factors + [c[1] for c in cap]
    return sweep(pts, circle(radius, sides), closed=closed, scale=factors, angle=60)
