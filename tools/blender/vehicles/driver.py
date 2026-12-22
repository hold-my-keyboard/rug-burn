# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""One toy driver for every shell: seated, with racing helmet, overalls, belts and gloves on the wheel.

    import driver
    at_wheel = driver.at_wheel(hub=(-0.6, 0.6, 3.0), radius=0.25, tilt=40)
    for slot, verts, faces in driver.figure(hip=(-0.6, 0.0, 2.6), room=1.1, **at_wheel):
        bag.add(slot, verts, faces)        # any kit that takes points and faces

or, without a kit, `driver.build("Driver", hip=..., **at_wheel)` for a Blender object with materials.
The arms reach well when the hub is 0.6 to 0.75 in front of the hip and 0.35 to 0.6 above it, times `size`.

Axes and units are those of every model: +Y forward, +Z up, 1 unit = 1 cm. Every piece is closed and its
faces point outwards; edges below 35 degrees want smooth shading. There are no UVs: use the flat projection
in centimetres that you use for boxes. The helmet is TrimPaint, so it wears the colours of the player's
paint job. About 2,000 triangles, 2,500 with legs.
"""

import math

from mathutils import Matrix, Vector

# A driver of 1.75 m at 1:64, in cm. `size` scales all of it.
UPPER_ARM, FOREARM, THIGH, SHIN = 0.45, 0.4, 0.64, 0.62
# Arms may be stretched this much before the figure looks wrong.
STRETCH = 1.25
# From the cushion to the top of the helmet.
HEIGHT = 1.24
# Body from the seat upwards: height, half width, half depth. The shoulders are at SHOULDER.
TORSO = [(0.0, 0.17, 0.13), (0.07, 0.21, 0.165), (0.24, 0.19, 0.145), (0.46, 0.235, 0.165), (0.62, 0.25, 0.145), (0.72, 0.17, 0.11), (0.8, 0.08, 0.08)]
SHOULDER, SHOULDER_X = 0.6, 0.22
WRIST = 0.1        # from the wrist to the middle of the fist
# Half axes of the helmet: across, along, up.
HELMET = (0.225, 0.265, 0.245)


def _oval(a, b, sides, power=2.6):
    """Points of a rounded rectangle in the XY plane, counter-clockwise."""
    pts = []
    for i in range(sides):
        c, s = math.cos(math.tau * i / sides), math.sin(math.tau * i / sides)
        pts.append((a * math.copysign(abs(c) ** (2 / power), c), b * math.copysign(abs(s) ** (2 / power), s)))
    return pts


def _bend(a, b, first, second, pole):
    """Where the elbow (or knee) between a and b sits when both bones have these lengths."""
    way = b - a
    far = way.length
    reach = (first + second) * 0.985
    if far > reach:
        stretch = far / reach
        if stretch > STRETCH:
            raise ValueError(f"driver: hand or foot is {far - reach * STRETCH:.2f} x size too far away; move the seat or the wheel")
        first, second = first * stretch, second * stretch
    along = way / far
    t = (first**2 - second**2 + far**2) / (2 * far)
    side = (pole - along * pole.dot(along)).normalized()
    return a + along * t + side * math.sqrt(max(first**2 - t**2, 0.0))


class _Pieces:
    """Collects closed pieces, already placed in the vehicle."""

    def __init__(self, place):
        self.place, self.out = place, []

    def add(self, slot, verts, faces):
        verts = [Vector(v) for v in verts]
        volume = sum(verts[f[0]].dot(verts[f[i]].cross(verts[f[i + 1]])) for f in faces for i in range(1, len(f) - 1))
        if volume < 0:
            faces = [f[::-1] for f in faces]
        self.out.append((slot, [tuple(self.place @ v) for v in verts], [tuple(f) for f in faces]))

    def loft(self, slot, rings):
        """Skins rings of equal length and closes both ends. A ring of one point is a tip."""
        verts, index = [], []
        for ring in rings:
            index.append(range(len(verts), len(verts) + len(ring)))
            verts += ring
        faces = []
        for a, b in zip(index, index[1:]):
            n = max(len(a), len(b))
            for k in range(n):
                j = (k + 1) % n
                if len(a) == 1:
                    faces.append((a[0], b[j], b[k]))
                elif len(b) == 1:
                    faces.append((a[k], a[j], b[0]))
                else:
                    faces.append((a[k], a[j], b[j], b[k]))
        if len(index[0]) > 1:
            faces.append(tuple(index[0])[::-1])
        if len(index[-1]) > 1:
            faces.append(tuple(index[-1]))
        self.add(slot, verts, faces)

    def tube(self, slot, path, radii, sides=8):
        """A round limb along a line of points, one radius per point."""
        rings, x = [], None
        for i, (p, r) in enumerate(zip(path, radii)):
            t = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
            hint = x if x is not None else (Vector((1, 0, 0)) if abs(t.x) < 0.8 else Vector((0, 0, 1)))
            x = (hint - t * hint.dot(t)).normalized()
            y = t.cross(x)
            rings.append([p + x * (r * math.cos(math.tau * k / sides)) + y * (r * math.sin(math.tau * k / sides)) for k in range(sides)])
        self.loft(slot, rings)

    def limb(self, slot, a, joint, b, radii):
        """Upper and lower half with a rounded elbow or knee. Five radii from a to b."""
        corner = (a.lerp(joint, 0.93) + b.lerp(joint, 0.93)) / 2
        path = [a, a.lerp(joint, 0.5), a.lerp(joint, 0.86), corner, b.lerp(joint, 0.86), b.lerp(joint, 0.4), b]
        r = radii
        self.tube(slot, path, [r[0], r[1], r[2], r[2], r[2], r[3], r[4]], 11)


def _torso(h):
    """Half width and half depth of the body at a height."""
    for (h0, a0, b0), (h1, a1, b1) in zip(TORSO, TORSO[1:]):
        if h <= h1:
            t = (h - h0) / (h1 - h0)
            return a0 + (a1 - a0) * t, b0 + (b1 - b0) * t
    return TORSO[-1][1:]


def _chest(x, h, out=0.0):
    """Point on the front of the body, `out` in front of it."""
    a, b = _torso(h)
    flat = max(1 - min(abs(x) / a, 0.98) ** 2.6, 0.0) ** (1 / 2.6)
    return Vector((x, b * flat + out, h))


def _skull(across, up, grow=0.0):
    """Point on the helmet: degrees to the right of the nose and above it."""
    az, el = math.radians(across), math.radians(up)
    d = Vector((math.cos(el) * math.sin(az), math.cos(el) * math.cos(az), math.sin(el)))
    r = 1 / math.sqrt(sum((d[i] / HELMET[i]) ** 2 for i in range(3)))
    chin = 0.05 * math.exp(-(((up + 24) / 20) ** 2)) * max(0.0, math.cos(az)) ** 2.5
    return d * (r + chin + grow)


def _head(out, neck, turn, nod, helmet, stripe):
    """Full-face helmet: shell, dark visor in front of a dark face, crest, pivots and a breathing slot."""
    place = Matrix.Translation(neck + Vector((0, 0.015, 0.185))) @ Matrix.Rotation(math.radians(-turn), 4, "Z") @ Matrix.Rotation(math.radians(-nod), 4, "X")
    sides = 20

    def ring(up, grow=0.0):
        return [place @ _skull(360 * k / sides, up, grow) for k in range(sides)]

    rim = [p.lerp(place @ Vector((0, 0, -0.17)), 0.35) for p in ring(-50)]
    out.loft(helmet, [rim] + [ring(up) for up in (-50, -36, -22, -8, 8, 24, 41, 58, 75)] + [[place @ _skull(0, 90)]])
    # The face is a dark sheet, the visor a glossy one in front of it: right for black and for clear glass.
    for slot, lift, low, high, wide in (("InteriorDark", 0.004, -7, 25, 66), ("WindowTint", 0.013, -10, 28, 70)):
        rings = []
        for i in range(9):
            az = wide * (i / 4 - 1)
            edge = [_skull(az, low, -0.02), _skull(az, low, lift), _skull(az, (low + high) / 2, lift), _skull(az, high, lift), _skull(az, high, -0.02)]
            rings.append([place @ p for p in edge])
        out.loft(slot, rings)
    crest = []
    for up in (33, 48, 64, 80, 96, 112, 130, 150, 172, 195):
        crest.append([place @ (_skull(0, up, g) + Vector((x, 0, 0))) for x, g in ((-0.045, -0.02), (-0.04, 0.008), (0.04, 0.008), (0.045, -0.02))])
    out.loft(stripe, crest)
    for side in (-1, 1):
        at, n = _skull(side * 78, 9), Vector((side, 0.12, 0.05)).normalized()
        out.tube("ZincAlloy", [place @ (at + n * t) for t in (-0.02, 0.016, 0.026)], [0.036, 0.036, 0.024], 8)
    slit = [[place @ (_skull(az, up, g)) for up, g in ((-29, -0.02), (-29, 0.004), (-20, 0.004), (-20, -0.02))] for az in (-16, 0, 16)]
    out.loft("InteriorDark", slit)


def _arm(out, shoulder, hand, grip, side, suit, glove):
    """Sleeve, gauntlet, and a fist that closes around the rim."""
    reach = (hand - shoulder).normalized()
    wrist = hand - reach * WRIST
    elbow = _bend(shoulder, wrist, UPPER_ARM, FOREARM, Vector((side * 0.7, -0.1, -1)))
    out.limb(suit, shoulder, elbow, wrist, (0.09, 0.088, 0.078, 0.068, 0.048))
    out.tube(glove, [wrist.lerp(elbow, 0.3), wrist.lerp(elbow, 0.27), wrist], [0.058, 0.08, 0.064], 11)
    ahead = (hand - elbow).normalized()
    g = grip.normalized()
    ahead = (ahead - g * ahead.dot(g)).normalized()
    across = g.cross(ahead)
    fist = []
    for t, s in ((-0.095, 0.5), (-0.075, 0.92), (-0.02, 1.0), (0.035, 1.0), (0.078, 0.9), (0.096, 0.5)):
        fist.append([hand + g * t + ahead * (v * s - 0.012) + across * (u * s) for u, v in _oval(0.066, 0.08, 10)])
    out.loft(glove, fist)
    inner = across * (-side if across.x > 0 else side) * 0.05
    out.tube(glove, [hand + g * 0.05 + inner - ahead * 0.05, hand + g * 0.085 + inner + ahead * 0.0, hand + g * 0.08 + inner * 0.7 + ahead * 0.06], [0.03, 0.028, 0.02], 6)


def _leg(out, hip, foot, suit, boot):
    """Trouser leg and a boot that points forward."""
    ankle = foot + Vector((0, -0.04, 0.11))
    knee = _bend(hip, ankle, THIGH, SHIN, Vector((hip.x * 1.5, 0.3, 1)))
    out.limb(suit, hip, knee, ankle, (0.12, 0.115, 0.1, 0.085, 0.066))
    rings = []
    for y, w, low, high in ((-0.13, 0.05, 0.02, 0.1), (-0.1, 0.07, 0.0, 0.13), (0.03, 0.075, 0.0, 0.14), (0.14, 0.085, 0.0, 0.1), (0.22, 0.07, 0.0, 0.075), (0.26, 0.035, 0.015, 0.05)):
        rings.append([foot + Vector((x, y, (low + high) / 2 + z)) for x, z in _oval(w, (high - low) / 2, 8, 3.2)])
    out.loft(boot, rings)


def at_wheel(hub, radius, tilt, up=12.0):
    """Hands on a steering wheel, as arguments for `figure`. `tilt` is 0 for a wheel that lies flat and 90
    for one that stands upright: trucks have 25 to 40, sports cars 65 to 75. `up` is how far above the
    middle the hands hold the rim, in degrees."""
    m = Matrix.Translation(Vector(hub)) @ Matrix.Rotation(math.radians(tilt), 4, "X")
    a = math.radians(up)
    hands = [m @ Vector((side * radius * math.cos(a), radius * math.sin(a), 0)) for side in (-1, 1)]
    return {"hands": hands, "grip": m.to_3x3() @ Vector((0, 1, 0))}


def _easy_lean(hands):
    """How far the back may lean until the arms are nearly straight. Below 0 the driver bends forward."""
    for lean in range(16, -13, -2):
        tilt = Matrix.Rotation(math.radians(lean), 4, "X")
        far = max((hand - tilt @ Vector((side * SHOULDER_X, 0, SHOULDER))).length for side, hand in zip((-1, 1), hands))
        if far - WRIST <= (UPPER_ARM + FOREARM) * 0.9:
            break
    return lean


def figure(
    hip,
    hands,
    feet=None,
    grip=(0, 0.75, 0.66),
    size=1.0,
    room=None,
    lean=None,
    turn=0.0,
    nod=4.0,
    helmet="TrimPaint",
    stripe="ColorPlastic#23262c",
    suit="ColorPlastic#d9cdb2",
    glove="ColorPlastic#2b2e35",
    belts=True,
):
    """The driver as a list of (slot, points, faces).

    `hip` is the point on the cushion, `hands` are the two places on the rim (left, right), `feet` the two
    heels on the floor or None when nobody can see them (saves 420 triangles). `grip` is the direction of
    the rim inside the fists. At `size` 1 the top of the helmet is HEIGHT above the cushion; `room`, the
    height from the cushion to the ceiling, makes the figure small enough. `lean` tilts the back rearwards
    (None: as far as the arms allow), `turn` and `nod` move the head to the right and down, in degrees."""
    if room is not None:
        size = min(size, (room - 0.03) / HEIGHT)
    place = Matrix.Translation(Vector(hip)) @ Matrix.Scale(size, 4)
    back = place.inverted()
    out = _Pieces(place)
    hands = [back @ Vector(hand) for hand in hands]
    tilt = Matrix.Rotation(math.radians(_easy_lean(hands) if lean is None else lean), 4, "X")

    out.loft(suit, [[tilt @ Vector((x, y, h)) for x, y in _oval(a, b, 14)] for h, a, b in TORSO])
    neck = tilt @ Vector((0, 0, TORSO[-1][0]))
    _head(out, neck, turn, nod, helmet, stripe)
    # padded collar between body and helmet
    collar = [(0.1, -0.05), (0.16, -0.035), (0.175, 0.0), (0.15, 0.035), (0.1, 0.04)]
    out.loft("BlackPlastic", [[neck + tilt.to_3x3() @ Vector((r * math.cos(math.tau * k / 14), r * math.sin(math.tau * k / 14), h)) for k in range(14)] for r, h in collar])

    if belts:
        web = "ColorPlastic#b3231c"
        for side in (-1, 1):
            rows = [(0.7, 0.115), (0.62, 0.12), (0.5, 0.115), (0.37, 0.1), (0.24, 0.07), (0.14, 0.04)]
            strap = [[tilt @ _chest(side * x + u, h, d) for u, d in ((-0.034, -0.03), (-0.034, 0.012), (0.034, 0.012), (0.034, -0.03))] for h, x in rows]
            out.loft(web, strap)
        lap = [[tilt @ _chest(x, 0.12 + v, d) for v, d in ((-0.034, -0.03), (-0.034, 0.01), (0.034, 0.01), (0.034, -0.03))] for x in (-0.2, -0.17, -0.1, 0.0, 0.1, 0.17, 0.2)]
        out.loft(web, lap)
        at = _chest(0, 0.13)
        out.tube("Chrome", [tilt @ (at + Vector((0, y, 0))) for y in (-0.02, 0.026, 0.036)], [0.052, 0.052, 0.036], 8)

    grip = Vector(grip)
    for side, hand in zip((-1, 1), hands):
        _arm(out, tilt @ Vector((side * SHOULDER_X, 0, SHOULDER)), hand, grip, side, suit, glove)
    for side, foot in zip((-1, 1), feet or ()):
        _leg(out, Vector((side * 0.1, 0.06, 0.1)), back @ Vector(foot), suit, glove)
    return out.out


def build(name, **where):
    """The same as a Blender object with materials, ready for `toylib.join`."""
    import bpy
    import toylib as tk

    verts, faces, slots, use = [], [], [], []
    for slot, points, sides in figure(**where):
        if slot not in slots:
            slots.append(slot)
        faces += [tuple(k + len(verts) for k in f) for f in sides]
        use += [slots.index(slot)] * len(sides)
        verts += points
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    for slot in slots:
        kind, _, color = slot.partition("#")
        mesh.materials.append(tk.material(kind, f"#{color}" if color else None))
    mesh.polygons.foreach_set("material_index", use)
    return tk.add_object(name, mesh)
