# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Building blocks shared by the two Big Rig shells, Longhaul and Slabside.

A `Bag` collects plain lists of points and faces per material slot, so a row of fifty rivets or a ladder of
thirty rungs costs milliseconds instead of fifty Blender objects. Curved sheet metal with openings and
shut lines is made in bigrig_skin.py and then put into a Bag as well.

Axes are those of toylib: +X right, +Y forward, +Z up, one unit is one centimetre.
"""

import math

import bpy
import toylib as tk
from bigrig_shape import (  # noqa: F401  (the other modules take these from here)
    TAU,
    UP,
    circle,
    clamp,
    curve,
    evenly,
    fillet,
    frame,
    inset,
    lerp,
    needed,
    resample,
    round_enough,
    rrect,
    shoulder,
    smooth,
    tangents,
    transported,
    turned,
    wall,
)
from mathutils import Matrix, Vector

# Bars and strips leave out points that lie closer than this to the straight way between their neighbours.
SMOOTH_ENOUGH = 0.0025


class Soup:
    """Points, faces, and optional texture coordinates and normals of one material. `fine` marks faces
    that simpler levels of detail leave out together, such as the letters of a word."""

    def __init__(self):
        self.v, self.f, self.uv, self.n, self.fine = [], [], [], [], []


def signed_volume(verts, faces):
    total = 0.0
    for f in faces:
        a = verts[f[0]]
        for i in range(1, len(f) - 1):
            b, c = verts[f[i]], verts[f[i + 1]]
            total += (
                a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
            )
    return total


class Bag:
    """Everything one node of the model is made of. A slot is "Chrome" or "ColorPlastic#ff8800"."""

    def __init__(self):
        self.slots = {}

    # -- raw ----------------------------------------------------------------------------------

    def add(self, slot, verts, faces, m=None, uvs=None, normals=None, orient=True, fine=False):
        """Adds a closed piece. Faces are turned outwards unless `orient` is off."""
        if m is not None:
            verts = [m @ Vector(p) for p in verts]
        verts = [(p[0], p[1], p[2]) for p in verts]
        flip = orient and signed_volume(verts, faces) < 0
        s = self.slots.setdefault(slot, Soup())
        base = len(s.v)
        s.v.extend(verts)
        for i, f in enumerate(faces):
            uv = uvs[i] if uvs else None
            nn = normals[i] if normals else None
            if flip:
                f, uv = f[::-1], uv[::-1] if uv else None
                nn = nn[::-1] if nn else None
            s.f.append(tuple(k + base for k in f))
            s.uv.append(uv)
            s.n.append(nn)
            s.fine.append(fine)

    def extend(self, other, m=None):
        """Copies another bag into this one, moved by `m`."""
        flip = m is not None and m.determinant() < 0
        turn = m.to_3x3().inverted().transposed() if m is not None else None
        for slot, o in other.slots.items():
            s = self.slots.setdefault(slot, Soup())
            base = len(s.v)
            s.v.extend(o.v if m is None else [tuple(m @ Vector(p)) for p in o.v])
            s.fine.extend(o.fine)
            for f, uv, nn in zip(o.f, o.uv, o.n):
                f = tuple(k + base for k in f)
                if nn and turn is not None:
                    nn = [tuple((turn @ Vector(q)).normalized()) for q in nn]
                if flip:
                    f, uv, nn = f[::-1], uv[::-1] if uv else None, nn[::-1] if nn else None
                s.f.append(f)
                s.uv.append(uv)
                s.n.append(nn)
        return self

    def both(self, other):
        """Adds a bag and its mirror image across the middle plane."""
        self.extend(other)
        return self.extend(other, Matrix.Scale(-1, 4, (1, 0, 0)))

    def recolor(self, old, new):
        if old in self.slots:
            piece = Bag()
            piece.slots[new] = self.slots.pop(old)
            self.extend(piece)
        return self

    def triangles(self):
        return sum(len(f) - 2 for s in self.slots.values() for f in s.f)

    # -- simple solids ------------------------------------------------------------------------

    def box(self, slot, at, size, bevel=0.02, rot=None, m=None):
        """A box with chamfered edges. `rot` in degrees, or a full matrix `m` (then `at` is local)."""
        h = [s / 2 for s in size]
        b = min(bevel, min(h) * 0.9)
        verts, index = [], {}
        for sx in (-1, 1):
            for sy in (-1, 1):
                for sz in (-1, 1):
                    s = (sx, sy, sz)
                    for axis in range(3):
                        index[(s, axis)] = len(verts)
                        verts.append([s[k] * (h[k] if k == axis or b <= 0 else h[k] - b) for k in range(3)])
        faces = []
        ring = ((-1, -1), (1, -1), (1, 1), (-1, 1))

        def out(face, normal):
            a, c, d = (Vector(verts[face[k]]) for k in (0, 1, 2))
            return face if (c - a).cross(d - a).dot(normal) > 0 else face[::-1]

        for axis in range(3):
            u, w = [k for k in range(3) if k != axis]
            for s in (-1, 1):
                quad = []
                for su, sw in ring:
                    c = [0, 0, 0]
                    c[axis], c[u], c[w] = s, su, sw
                    quad.append(index[(tuple(c), axis)])
                normal = Vector([s if k == axis else 0 for k in range(3)])
                faces.append(out(tuple(quad), normal))
            if b > 0:
                for su, sw in ring:
                    c0, c1 = [0, 0, 0], [0, 0, 0]
                    c0[axis], c0[u], c0[w] = -1, su, sw
                    c1[axis], c1[u], c1[w] = 1, su, sw
                    quad = (index[(tuple(c0), u)], index[(tuple(c1), u)], index[(tuple(c1), w)], index[(tuple(c0), w)])
                    normal = Vector([0, 0, 0])
                    normal[u], normal[w] = su, sw
                    faces.append(out(quad, normal))
        if b > 0:
            for s in {k[0] for k in index}:
                faces.append(out(tuple(index[(s, a)] for a in range(3)), Vector(s)))
        if m is None:
            m = turned(at, rot) if rot else Matrix.Translation(Vector(at))
        else:
            m = m @ (turned(at, rot) if rot else Matrix.Translation(Vector(at)))
        self.add(slot, verts, faces, m, orient=False)

    def lathe(self, slot, profile, at=(0, 0, 0), axis=UP, sides=24, x=None, loop=False, m=None, start=0.0):
        """Turns (radius, height) points around `axis`. `loop` joins the end to the start (rings, pipes)."""
        sides = round_enough(sides, max(r for r, _ in profile))
        verts, rings = [], []
        for r, h in profile:
            if r <= 1e-6:
                rings.append([len(verts)])
                verts.append((0.0, 0.0, h))
            else:
                rings.append(list(range(len(verts), len(verts) + sides)))
                verts += [(r * math.cos(start + TAU * k / sides), r * math.sin(start + TAU * k / sides), h) for k in range(sides)]
        along = [0.0]
        for a, b in zip(profile, profile[1:]):
            along.append(along[-1] + math.hypot(b[0] - a[0], b[1] - a[1]))
        widest = max(r for r, _ in profile)
        faces, uvs = [], []
        pairs = list(zip(range(len(rings)), range(1, len(rings))))
        if loop:
            pairs.append((len(rings) - 1, 0))
        for i, j in pairs:
            a, b = rings[i], rings[j]
            va, vb = along[i], along[j] if j > i else along[i] + math.dist(profile[i], profile[j])
            for k in range(sides):
                k2 = (k + 1) % sides
                u0, u1 = widest * TAU * k / sides, widest * TAU * (k + 1) / sides
                if len(a) == 1 and len(b) == 1:
                    continue
                if len(a) == 1:
                    faces.append((a[0], b[k2], b[k]))
                    uvs.append(((u0, va), (u1, vb), (u0, vb)))
                elif len(b) == 1:
                    faces.append((a[k], a[k2], b[0]))
                    uvs.append(((u0, va), (u1, va), (u0, vb)))
                else:
                    faces.append((a[k], a[k2], b[k2], b[k]))
                    uvs.append(((u0, va), (u1, va), (u1, vb), (u0, vb)))
        if not loop:
            for ring, order in ((rings[0], -1), (rings[-1], 1)):
                if len(ring) > 1:
                    faces.append(tuple(ring[::order]))
                    uvs.append(tuple((verts[k][0], verts[k][1]) for k in ring[::order]))
        # The ribs of a lens run straight across it, not around it: leave its UVs to the flat projection.
        self.add(slot, verts, faces, m if m is not None else frame(at, axis, x), None if slot.endswith("Lens") else uvs)

    def cyl(self, slot, a, b, r, r2=None, sides=20, bevel=0.02):
        """A cylinder or cone from point a to point b with chamfered rims."""
        a, b = Vector(a), Vector(b)
        h = (b - a).length
        r2 = r if r2 is None else r2
        e = min(bevel, r * 0.6, r2 * 0.6, h * 0.45)
        prof = [(r - e, 0), (r, e), (r2, h - e), (r2 - e, h)] if e > 0 else [(r, 0), (r2, h)]
        self.lathe(slot, prof, a, b - a, sides)

    def pipe(self, slot, a, b, r, bore, sides=20, bevel=0.015):
        """A pipe with a bore, closed at both ends: rings, bezels, exhaust tips."""
        a, b = Vector(a), Vector(b)
        h = (b - a).length
        e = min(bevel, (r - bore) * 0.45, h * 0.45)
        prof = [(bore + e, 0), (r - e, 0), (r, e), (r, h - e), (r - e, h), (bore + e, h), (bore, h - e), (bore, e)]
        self.lathe(slot, prof, a, b - a, sides, loop=True)

    def ball(self, slot, at, r, sides=14, rings=8, scale=(1, 1, 1), m=None):
        prof = [(r * math.sin(math.pi * i / rings), -r * math.cos(math.pi * i / rings)) for i in range(rings + 1)]
        prof[0], prof[-1] = (0, -r), (0, r)
        place = m if m is not None else Matrix.Translation(Vector(at)) @ Matrix.Diagonal((*scale, 1))
        self.lathe(slot, prof, sides=sides, m=place)

    def prism(self, slot, outline, m, depth, bevel=0.015, both=True):
        """A 2D outline in the local XY plane, pushed along local Z from 0 to `depth`, edges chamfered."""
        n = len(outline)
        b = min(bevel, abs(depth) * 0.45)
        small = inset(outline, b) if b > 0 else outline
        if b > 0:
            layers = [(small if both else outline, 0.0)]
            if both:
                layers.append((outline, b))
            layers += [(outline, depth - b), (small, depth)]
        else:
            layers = [(outline, 0.0), (outline, depth)]
        verts = [(p[0], p[1], z) for pts, z in layers for p in pts]
        faces = []
        for i in range(len(layers) - 1):
            for k in range(n):
                k2 = (k + 1) % n
                faces.append((i * n + k, i * n + k2, (i + 1) * n + k2, (i + 1) * n + k))
        faces.append(tuple(range(n))[::-1])
        faces.append(tuple(range((len(layers) - 1) * n, len(layers) * n)))
        self.add(slot, verts, faces, m)

    def plate(self, slot, at, normal, w, h, thick, r=0.06, up=UP, bevel=0.015, k=3):
        """A rounded plate lying with its back on `at`, `w` wide and `h` high as seen from the front."""
        self.prism(slot, rrect(w, h, r, k), wall(at, normal, up), thick, bevel)

    # -- lofts and sweeps ---------------------------------------------------------------------

    def loft(self, slot, rings, closed=True, caps=True, wrap=False, orient=True, normals=None, hidden=False):
        """Skins rings of equal length. Texture runs along the rings (u) and from ring to ring (v).
        `hidden` leaves out the side between the first two points of every ring."""
        n = len(rings[0])
        verts = [tuple(p) for ring in rings for p in ring]
        around, along = [0.0], [0.0]
        for a, b in zip(rings[0], list(rings[0][1:]) + [rings[0][0]]):
            around.append(around[-1] + (Vector(b) - Vector(a)).length)
        for a, b in zip(rings, list(rings[1:]) + [rings[0]]):
            along.append(along[-1] + sum((Vector(q) - Vector(p)).length for p, q in zip(a, b)) / n)
        faces, uvs, nrm = [], [], []
        count = len(rings)
        for i in range(count if wrap else count - 1):
            j = (i + 1) % count
            for k in range(n if closed else n - 1):
                k2 = (k + 1) % n
                faces.append((i * n + k, i * n + k2, j * n + k2, j * n + k))
                uvs.append(((around[k], along[i]), (around[k + 1], along[i]), (around[k + 1], along[i + 1]), (around[k], along[i + 1])))
                if normals:
                    nrm.append((normals[i][k], normals[i][k2], normals[j][k2], normals[j][k]))
        if caps and closed and not wrap:
            faces.append(tuple(range(n))[::-1])
            faces.append(tuple(range((count - 1) * n, count * n)))
            uvs += [None, None]
            nrm += [None, None]
        if hidden:
            if orient and signed_volume(verts, faces) < 0:
                faces, uvs = [f[::-1] for f in faces], [uv[::-1] if uv else None for uv in uvs]
            keep = [i for i in range(len(faces)) if i % n or len(faces[i]) > 4 or i >= n * (count if wrap else count - 1)]
            faces, uvs, orient = [faces[i] for i in keep], [uvs[i] for i in keep], False
        self.add(slot, verts, faces, None, uvs, nrm if normals else None, orient)

    def tube(self, slot, path, r, sides=10, corner=0.0, k=4, closed=False, taper=1.0, round_ends=False):
        """A round bar along a line, its corners rounded with radius `corner`. It carries the normals of the
        true circle, so that thin rails with five or six sides still shine like round ones."""
        sides = round_enough(sides, r)
        pts = [Vector(p) for p in (fillet(path, corner, k, closed) if corner > 0 else path)]
        radii = [r * lerp(1.0, taper, i / max(1, len(pts) - 1)) for i in range(len(pts))]
        keep = needed([pts], SMOOTH_ENOUGH, closed)
        pts, radii = [pts[i] for i in keep], [radii[i] for i in keep]
        if round_ends and not closed:
            first, last = (pts[0] - pts[1]).normalized(), (pts[-1] - pts[-2]).normalized()
            pts = [pts[0] + first * r * 0.55, pts[0] + first * r * 0.25] + pts + [pts[-1] + last * r * 0.25, pts[-1] + last * r * 0.55]
            radii = [r * 0.45, r * 0.85] + radii + [radii[-1] * 0.85, radii[-1] * 0.45]
        cross = transported(pts, closed)
        out = [[a * math.cos(TAU * j / sides) + b * math.sin(TAU * j / sides) for j in range(sides)] for a, b in cross]
        rings = [[p + d * rad for d in ds] for p, ds, rad in zip(pts, out, radii)]
        if round_ends and not closed:
            for i, d, tip in ((0, first, 1.4), (1, first, 0.6), (-2, last, 0.6), (-1, last, 1.4)):
                out[i] = [(q + d * tip).normalized() for q in out[i]]
        self.loft(slot, rings, wrap=closed, caps=not closed, normals=[[tuple(d) for d in ds] for ds in out])

    def sweep(self, slot, profile, pts, normals, closed=False, taper_ends=0):
        """Moves a closed 2D profile along a line on a surface. Profile x is sideways, y along the normal.
        When the first two points lie deep in the surface, the side between them is left out."""
        pts = [Vector(p) for p in pts]
        if len(normals) != len(pts):
            raise ValueError(f"sweep: {len(pts)} points but {len(normals)} normals")
        ts = tangents(pts, closed)
        if not taper_ends:
            top = max(y for _, y in profile)
            keep = needed([pts, [p + Vector(n) * top for p, n in zip(pts, normals)]], SMOOTH_ENOUGH, closed)
            pts, ts, normals = ([values[i] for i in keep] for values in (pts, ts, normals))
        rings = []
        last = len(pts) - 1
        for i, (p, t, nn) in enumerate(zip(pts, ts, normals)):
            side = t.cross(Vector(nn)).normalized()
            up = side.cross(t)
            s = 1.0
            if taper_ends and not closed:
                s = math.sqrt(clamp((min(i, last - i) + 0.35) / taper_ends))
            rings.append([p + side * (x * s) + up * (y * s if y > 0 else y) for x, y in profile])
        self.loft(slot, rings, wrap=closed, caps=not closed, hidden=max(profile[0][1], profile[1][1]) < -0.015)

    # -- fasteners ----------------------------------------------------------------------------

    def rivet(self, slot, at, normal, r=0.045, h=0.035, sides=6):
        """A rivet head with few corners but the shading of a dome. Its hidden underside is left open."""
        m = frame(at, normal)
        sides = 5 if r < 0.03 else sides
        prof = ((r, -0.012), (r * 0.5, h)) if r < 0.036 else ((r, -0.02), (r * 0.8, h * 0.68), (r * 0.36, h))
        last = len(prof) - 1
        verts = [(q * math.cos(TAU * k / sides), q * math.sin(TAU * k / sides), z) for q, z in prof for k in range(sides)]
        faces = [(i * sides + k, i * sides + (k + 1) % sides, (i + 1) * sides + (k + 1) % sides, (i + 1) * sides + k) for i in range(last) for k in range(sides)]
        faces.append(tuple(range(last * sides, (last + 1) * sides)))
        lean = [0.25, 1.9] if last == 1 else [0.15, 1.0, 2.6]
        turn = m.to_3x3()
        dome = [tuple((turn @ Vector((x / q, y / q, lean[i // sides]))).normalized()) for i, (x, y, _) in enumerate(verts) for q in (prof[i // sides][0],)]
        self.add(slot, verts, faces, m, normals=[[dome[k] for k in f] for f in faces], orient=False)

    def rivets(self, slot, points, normal, r=0.045, h=0.035, sides=6):
        for p in points:
            self.rivet(slot, p, normal, r, h, sides)

    def rivet_row(self, slot, a, b, normal, step=0.22, r=0.045, h=0.035, sides=6, ends=True):
        a, b = Vector(a), Vector(b)
        for i, t in evenly([a, b], step, ends=ends):
            self.rivet(slot, a.lerp(b, t if i == 0 else 1.0), normal, r, h, sides)

    def bolt(self, slot, at, normal, r=0.06, h=0.05, washer=True, turn=0.0):
        """A hexagon head on a washer."""
        m = frame(at, normal)
        base = 0.0
        if washer:
            self.lathe(slot, [(r * 1.45, -0.02), (r * 1.4, h * 0.26)], sides=8, m=m)
            base = h * 0.24
        self.lathe(slot, [(r, base - 0.02), (r, h * 0.85 + base), (r * 0.82, h + base)], sides=6, m=m, start=turn)

    def screw(self, slot, at, normal, r=0.06, h=0.03, turn=0.4):
        """A pan head with a slot across it."""
        m = frame(at, normal)
        self.lathe(slot, [(r, -0.03), (r, h * 0.5), (r * 0.8, h)], sides=12, m=m)
        self.box("BlackPlastic", (0, 0, h), (r * 1.7, r * 0.3, 0.012), 0.0, m=m @ Matrix.Rotation(turn, 4, "Z"))

    def tread(self, slot, m, w, h, step=0.13, height=0.014):
        """Anti-slip pattern: rows of small raised lozenges on a flat plate, local XY plane of `m`."""
        nx, ny = max(1, round(w / step)), max(1, round(h / step))
        a, b = step * 0.42, step * 0.13
        for i in range(nx):
            for j in range(ny):
                c = Vector(((i + 0.5) / nx - 0.5, (j + 0.5) / ny - 0.5, 0))
                c = Vector((c.x * w, c.y * h, 0))
                u, v = (Vector((0.707, 0.707, 0)), Vector((-0.707, 0.707, 0)))
                if (i + j) % 2:
                    u, v = v, -u
                pts = [c + u * a, c + v * b, c - u * a, c - v * b, c + Vector((0, 0, height))]
                self.add(slot, pts, [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)], m, orient=False)

    # -- letters and Blender objects ----------------------------------------------------------

    def text(self, slot, body, m, size, depth, spacing=1.0, bold=0.0):
        """Solid letters centred on the origin of `m`, standing up along its Z axis. `bold` thickens them."""
        font = bpy.data.curves.new("letters", "FONT")
        font.body, font.size, font.extrude = body, size, depth / 2
        font.align_x, font.align_y = "CENTER", "CENTER"
        font.space_character, font.offset = spacing, bold
        font.resolution_u = 2
        obj = bpy.data.objects.new("letters", font)
        bpy.context.scene.collection.objects.link(obj)
        self.absorb(tk.to_mesh(obj), slot, m @ Matrix.Translation((0, 0, depth / 2 - 0.01)), fine=True)

    def absorb(self, obj, slot=None, m=None, fine=False):
        """Takes the faces of a Blender object (with stored normals, if any) and removes the object.

        Without `slot`, the object's own material names are used."""
        bpy.context.view_layer.update()
        mesh = obj.data
        place = obj.matrix_world if m is None else m @ obj.matrix_world
        stored = mesh.attributes.get("skin_normal")
        verts = [tuple(place @ v.co) for v in mesh.vertices]
        names = [slot or mat.name.split(".")[0] for mat in mesh.materials] or [slot]
        turn = place.to_3x3().inverted().transposed()
        parts = {}
        for poly in mesh.polygons:
            name = slot or names[poly.material_index]
            index, vs, fs, ns = parts.setdefault(name, ({}, [], [], []))
            face, normal = [], []
            for loop in poly.loop_indices:
                v = mesh.loops[loop].vertex_index
                if v not in index:
                    index[v] = len(vs)
                    vs.append(verts[v])
                face.append(index[v])
                if stored:
                    normal.append(tuple(stored.data[loop].vector))
            fs.append(tuple(face))
            known = stored and all(abs(q[0]) + abs(q[1]) + abs(q[2]) > 0.5 for q in normal)
            ns.append([tuple((turn @ Vector(q)).normalized()) for q in normal] if known else None)
        for name, (_, vs, fs, ns) in parts.items():
            self.add(name, vs, fs, normals=ns, orient=False, fine=fine)
        bpy.data.objects.remove(obj)
        return self

    def build(self, name):
        """One Blender object with a material per slot. Known normals end up in `skin_normal`."""
        verts, faces, slots, uvs, normals, fine = [], [], [], [], [], []
        used = [s for s in self.slots if self.slots[s].f]
        for index, slot in enumerate(used):
            s = self.slots[slot]
            base = len(verts)
            verts += s.v
            faces += [tuple(k + base for k in f) for f in s.f]
            slots += [index] * len(s.f)
            uvs += s.uv
            normals += s.n
            fine += s.fine
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(verts, [], faces)
        mesh.polygons.foreach_set("material_index", slots)
        mesh.attributes.new("fine", "BOOLEAN", "FACE").data.foreach_set("value", fine)
        for slot in used:
            kind, _, color = slot.partition("#")
            mesh.materials.append(tk.material(kind, "#" + color if color else None))
        layer = mesh.uv_layers.new(name="UVMap")
        known = mesh.attributes.new("skin_normal", "FLOAT_VECTOR", "CORNER")
        flat_uv, flat_n = [], []
        for face, uv, nn in zip(faces, uvs, normals):
            if uv is None:
                a, b, c = (Vector(verts[face[k]]) for k in (0, 1, 2))
                q = (b - a).cross(c - a) if len(face) == 3 else (Vector(verts[face[2]]) - a).cross(Vector(verts[face[-1]]) - b)
                axis = max(range(3), key=lambda i: abs(q[i]))
                u, w = ((1, 2), (0, 2), (0, 1))[axis]
                uv = [(verts[k][u], verts[k][w]) for k in face]
            for p in uv:
                flat_uv += (p[0], p[1])
            for q in nn or [(0.0, 0.0, 0.0)] * len(face):
                flat_n += q
        layer.data.foreach_set("uv", flat_uv)
        known.data.foreach_set("vector", flat_n)
        mesh.update()
        if mesh.validate(verbose=False):
            print(f"note: {name} had broken faces, repaired")
        return tk.add_object(name, mesh)
