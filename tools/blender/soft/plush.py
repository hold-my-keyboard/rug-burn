# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Stuffed toys, all our own characters. The head points to +Y (-Z in the game).

* `bear`: "Captain Button", a sitting bear with an eye patch.
* `snake`: "Mile", 140 cm of road; the tail tip at -Y is the way up.
* `whale`: "Ramp Oh", up its back from the tail at -Y and off over the head.

`tools/game model soft/plush --preview [-- name name]`
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import footwear as fw  # noqa: E402
import sewing  # noqa: E402
import softlib as sl  # noqa: E402

tk = sl.tk

BLACK = "#17181c"


def rotation(x=0.0, y=0.0, z=0.0):
    """Turns around X, then Y, then Z, in degrees, as a matrix for rows of points."""
    x, y, z = np.radians([x, y, z])
    rx = np.array([[1, 0, 0], [0, math.cos(x), -math.sin(x)], [0, math.sin(x), math.cos(x)]])
    ry = np.array([[math.cos(y), 0, math.sin(y)], [0, 1, 0], [-math.sin(y), 0, math.cos(y)]])
    rz = np.array([[math.cos(z), -math.sin(z), 0], [math.sin(z), math.cos(z), 0], [0, 0, 1]])
    return (rz @ ry @ rx).T


def pile(v, n, seed, clump=1.7, amount=0.16):
    """The nap of the plush lies in tufts."""
    return v + n * (amount * (1.0 - 1.7 * np.abs(sl.vnoise(v / clump, seed)) + 0.5 * sl.vnoise(v / (clump * 0.5) + 4.0, seed + 2)))[:, None]


def blob(name, radii, at, color, turn=(0, 0, 0), size=(30, 22), shape=None, seam=None, seed=1, slot="Plush", amount=0.16, sag=0.0):
    """A stuffed part: an ellipsoid, changed by `shape(unit points) -> points`, with a sewn groove where
    `seam(unit points)` is 0."""
    nu, nv = size
    lat = np.linspace(0.0, np.pi, nv)
    lon = np.linspace(0, 2 * np.pi, nu, endpoint=False)
    unit = np.stack([np.sin(lat)[:, None] * np.cos(lon), np.sin(lat)[:, None] * np.sin(lon), np.repeat(np.cos(lat)[:, None], nu, 1)], -1)
    v = unit * np.asarray(radii, float)
    if shape:
        v = shape(unit, v)
    faces = sl.grid_faces(nv, nu, wrap_v=True)
    n = sl.vertex_normals(v.reshape(-1, 3), faces).reshape(v.shape)
    if (n * unit).sum() < 0:
        n, faces = -n, faces[:, ::-1]
    n[0], n[-1] = [0, 0, 1], [0, 0, -1]
    lumps = 0.022 * min(radii) * sl.fbm(unit * 2.1 + seed, 2, seed=seed)
    v = v + n * lumps[..., None]
    if seam:
        d = seam(unit) * np.mean(radii)
        along = np.arctan2(unit[..., 1] + unit[..., 0] * 0.3, unit[..., 2]) * np.mean(radii)
        pucker = np.exp(-((d / 1.3) ** 2)) * np.cos(along * 4.2) * 0.06
        v = v - n * (0.34 * np.exp(-((d / 0.42) ** 2)) - pucker)[..., None]
    flat = pile(v.reshape(-1, 3), n.reshape(-1, 3), seed, amount=amount)
    flat = flat @ rotation(*turn) + np.asarray(at, float)
    if sag:
        flat[:, 2] = np.maximum(flat[:, 2], sag + 0.12 * (flat[:, 2] - sag))
    obj = sl.make_mesh(name, flat, faces, slot, color)
    sl.weld(obj, 1e-3)
    tk.uv_cm(obj)
    return obj


def thread_on(target, points, inwards, color, out=0.02, count=60, **kind):
    """Stitches over a stuffed part along a line in space, pressed on from outside."""
    line = sl.spline(np.asarray(points, float), count)
    p, n = sl.cast(target, line, inwards)
    return fw.stitch_line("Thread", p + n * out, n, color, **kind)


def embroidery(target, points, inwards, color, radius=0.22, count=40):
    """A thick satin stitch line: mouths, brows."""
    line = sl.spline(np.asarray(points, float), count)
    p, n = sl.cast(target, line, inwards)
    return sl.tube_object("Embroidery", p + n * radius * 0.5, lambda t: radius * (0.35 + 0.65 * math.sin(math.pi * min(max(t, 0.03), 0.97)) ** 0.4), 8, "Canvas", color)


def button_eye(target, origin, inwards, radius, color=BLACK):
    p, n = sl.cast(target, [origin], inwards)
    p, n = p[0], n[0]
    parts = [sewing.button("Eye", p - n * 0.1, n, radius, "ColorPlastic", color, thick=0.55 * radius)]
    side = np.cross(n, [0.0, 0.0, 1.0])
    side /= np.linalg.norm(side)
    up = np.cross(side, n)
    # Two threads crossed through four holes.
    for sign in (-1, 1):
        a = p + n * (0.42 * radius) + (side + sign * up) * 0.22 * radius
        b = p + n * (0.42 * radius) - (side + sign * up) * 0.22 * radius
        parts.append(sl.tube_object("EyeThread", [a, (a + b) / 2 + n * 0.1 * radius, b], 0.09 * radius, 6, "Canvas", "#e9dfc9"))
    return parts


def finish(name, parts, shots):
    obj = tk.join("Plush", parts)
    sl.report([obj], name)
    tk.shade(obj, 75)
    tk.export("soft/" + name)
    if tk.wants_preview():
        for k, (eye, target, fov) in enumerate(shots):
            sl.shoot(f"{name}_{k}", eye, target, fov)


# ---------------------------------------------------------------------------------------------


def bear():
    sl.start()
    fur, light, felt, thread = "#a9713f", "#ead3a7", "#c8433c", "#5b3518"
    middle = lambda u: u[..., 0]

    def pear(u, v):
        v = v.copy()
        v[..., :2] *= (1.0 - 0.24 * sl.smoothstep(-0.2, 1.0, u[..., 2]))[..., None]
        v[..., 1] += 0.9 * sl.smoothstep(0.3, -0.7, u[..., 2]) * (u[..., 1] > 0)
        return v

    body = blob("Body", (9.4, 8.4, 10.2), (0, -1.8, 9.7), fur, size=(40, 30), shape=pear, seam=middle, seed=3, sag=0.25)

    def skull(u, v):
        v = v.copy()
        v[..., 0] *= 1.0 + 0.10 * sl.smoothstep(0.1, -0.7, u[..., 2])
        return v

    head = blob("Head", (9.3, 8.3, 8.0), (0, 0.4, 25.0), fur, turn=(-6, 0, 4), size=(44, 32), shape=skull, seam=middle, seed=5)
    muzzle = blob("Muzzle", (4.7, 3.9, 3.7), (0.3, 7.6, 22.6), light, turn=(-6, 0, 4), size=(28, 20), seam=middle, seed=8)
    parts = [body, head, muzzle]
    limbs = []
    for side in (-1, 1):
        tag = "R" if side > 0 else "L"

        def taper(u, v):
            v = v.copy()
            v[..., :2] *= (1.0 + 0.22 * sl.smoothstep(0.6, -0.8, u[..., 2]))[..., None]
            return v

        arm = blob("Arm" + tag, (3.3, 3.2, 7.6), (side * 9.6, 1.8, 11.6), fur, turn=(26, side * -20, side * 8), size=(24, 24), shape=taper, seam=lambda u: u[..., 1], seed=11 + side, sag=0.25)
        leg = blob("Leg" + tag, (4.4, 4.2, 8.4), (side * 6.9, 7.4, 4.0), fur, turn=(82, 0, side * -16), size=(26, 24), shape=taper, seam=lambda u: u[..., 0], seed=17 + side, sag=0.12)
        limbs += [arm, leg]
        # Felt soles, a little bigger than the end of the leg.
        toe = np.array([side * 6.9, 7.4, 4.0]) + np.array([0, 0, -1.0]) @ rotation(90, 0, side * -16) * 20.0
        inwards = np.array([0, 0, 1.0]) @ rotation(82, 0, side * -16)
        sole = sl.flat_shape("Sole", sl.disc(2.9, 26, 1.06), 0.2, "Canvas", light, edge=0.8)
        parts.append(sl.project(sole, leg, toe, np.cross([0, 0, 1.0], -inwards), (0, 0, 1.0), 0.02))
        ear = blob("Ear" + tag, (3.6, 1.5, 3.5), (side * 7.2, -0.4, 32.0), fur, turn=(-8, side * 24, side * -14), size=(24, 16), seed=23 + side, amount=0.1)
        inner = sl.flat_shape("EarFelt", sl.disc(2.3, 22, 0.98), 0.16, "Canvas", light, edge=0.8)
        parts += [ear, sl.project(inner, ear, (side * 7.35, 10.0, 32.1), (-1, 0, 0), (0, 0, 1), 0.0)]
    parts += limbs
    parts.append(blob("Tail", (2.6, 2.4, 2.4), (0, -10.4, 4.4), fur, size=(18, 14), seed=31))
    # Belly patch in light plush cloth, and a square repair with big stitches.
    belly = sl.flat_shape("Belly", sl.disc(5.0, 34, 1.16), 0.22, "Plush", light, edge=1.0)
    parts.append(sl.project(belly, body, (0, 20, 9.6), (-1, 0, 0), (0, 0, 1), 0.0))
    repair = sl.flat_shape("Repair", np.array([(-1.9, -1.7), (1.8, -1.9), (2.0, 1.6), (-1.7, 1.9)]), 0.16, "Canvas", "#3f7f8c", edge=0.7)
    parts.append(sl.project(repair, [body, belly], (3.0, 20, 7.0), (-1, 0, 0), (0.1, 0, 1), 0.02))
    edge = np.array([(-1.6, -1.45), (1.55, -1.6), (1.7, 1.35), (-1.45, 1.6), (-1.6, -1.45)])
    for a, b in zip(edge[:-1], edge[1:]):
        t = np.linspace(0, 1, 8)[:, None]
        q = a + (b - a) * t
        parts.append(thread_on([body, belly, repair], np.column_stack([3.0 - q[:, 0], np.full(8, 20.0), 7.0 + q[:, 1]]), (0, -1, 0), "#f4ead2", count=20, length=0.5, gap=0.25, thick=0.12))
    # Face: nose, mouth, one button eye, one eye patch with its strap.
    nose = blob("Nose", (1.75, 0.95, 1.2), (0.55, 11.2, 24.1), BLACK, turn=(-12, 0, 4), size=(18, 12), slot="ColorLeather", seed=2, amount=0.0)
    parts.append(nose)
    parts.append(embroidery(muzzle, [(0.55, 20, 23.0), (0.5, 20, 21.6)], (0, -1, 0), BLACK, 0.2, 12))
    parts.append(embroidery(muzzle, [(-2.1, 20, 21.5), (-1.0, 20, 20.7), (0.5, 20, 21.5), (1.9, 20, 20.6), (3.0, 20, 21.6)], (0, -1, 0), BLACK, 0.2, 36))
    parts += button_eye(head, (3.7, 20.0, 27.0), (0, -1, 0), 1.15)
    patch = sl.flat_shape("EyePatch", sl.spline(np.array([(-2.2, 1.5), (2.2, 1.7), (2.1, -0.4), (0.2, -2.1), (-2.0, -0.6), (-2.2, 1.5)]), 41)[:-1], 0.3, "ColorLeather", BLACK, edge=0.8)
    parts.append(sl.project(patch, head, (-3.5, 20, 27.0), (-1, 0, 0), (0, 0, 1), 0.05))
    # The strap runs from the patch over the forehead and behind the ear once around the head.
    a = np.linspace(0, 2 * np.pi, 60)
    normal = np.array([0.36, 0.0, 1.0]) / np.linalg.norm([0.36, 0.0, 1.0])
    e1 = np.cross(normal, [0, 1.0, 0])
    e1 /= np.linalg.norm(e1)
    e2 = np.cross(normal, e1)
    ring = np.array([-0.4, 0.4, 26.9]) + 16.0 * (np.cos(a)[:, None] * e1 + np.sin(a)[:, None] * e2)
    p, n = sl.cast(head, ring, np.array([-0.4, 0.4, 26.9]) - ring)
    parts.append(sl.ribbon_object("Strap", p + n * 0.12, np.cross(n, np.gradient(p, axis=0)), 0.8, 0.2, "ColorLeather", BLACK))
    # A ribbon around the neck with a bow, and the label every toy has.
    b = np.linspace(0, 2 * np.pi, 50)
    neck = np.stack([7.2 * np.cos(b), -0.9 + 6.7 * np.sin(b), 18.1 + 0.5 * np.sin(b)], -1)
    parts.append(sl.ribbon_object("Ribbon", neck, (0, 0, 1.0), 1.9, 0.35, "Canvas", felt))
    for side in (-1, 1):
        loop = sl.spline([(0, 6.3, 18.6), (side * 2.4, 7.2, 20.2), (side * 4.6, 7.0, 19.6), (side * 4.4, 7.3, 17.9), (side * 2.2, 7.4, 17.8), (0, 6.6, 18.4)], 30)
        parts.append(sl.ribbon_object("Bow", loop, (0.0, 1.0, 0.25), 1.9, 0.3, "Canvas", felt))
        tail = sl.spline([(0, 6.9, 18.4), (side * 1.6, 8.0, 16.6), (side * 2.8, 8.4, 14.2)], 16)
        parts.append(sl.ribbon_object("BowTail", tail, (1.0, 0.3, 0.0), 1.9, 0.3, "Canvas", felt))
    parts.append(tk.box("Knot", (1.7, 1.3, 1.6), (0, 7.1, 18.5), "Canvas", felt, bevel=0.45))
    tk.uv_cm(parts[-1])
    label = sl.ribbon_object("Label", sl.spline([(-8.4, -3.4, 5.4), (-10.6, -4.0, 5.0), (-11.6, -4.2, 3.9)], 12), (0.0, 1.0, 0.0), 2.4, 0.08, "Canvas", "#f7f4ec")
    parts.append(label)
    parts.append(thread_on(body, [(0.0, -14.0, 17.0), (0.0, -16.0, 11.0), (0.0, -14.0, 6.0)], (0, 1, 0), thread, count=30, length=0.6, gap=0.5, thick=0.12))
    for o in [body, head, muzzle, *limbs]:
        sl.hull_of(o, "Fabric", o.name.lower())
    finish("bear", parts, [((34, 62, 20), (0, 0, 15), 34), ((-52, 34, 34), (0, 0, 15), 36), ((8, 58, 7), (0, 0, 15), 36)])


def snake():
    sl.start()
    green, yellow, cream, red = "#5b9a4a", "#f2c33d", "#efe3bd", "#d8433b"
    ys = np.linspace(-70.0, 70.5, 190)
    path = np.stack([18.0 * np.sin(ys / 70 * math.pi * 1.25), ys], -1)
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
    tangent = np.gradient(path, axis=0)
    tangent /= np.linalg.norm(tangent, axis=1, keepdims=True)
    side = np.stack([tangent[:, 1], -tangent[:, 0]], -1)
    marks = [-70.0, -66, -56, -44, -32, 40, 48, 54, 60, 65, 68.5, 70.0, 70.5]
    half = np.interp(ys, marks, [0.25, 1.5, 3.4, 5.2, 5.9, 5.8, 5.3, 6.6, 7.6, 7.2, 5.2, 2.8, 0.3])
    height = np.interp(ys, marks, [0.3, 0.7, 1.9, 3.3, 4.4, 4.4, 4.2, 4.5, 4.4, 3.5, 2.5, 1.7, 0.9])
    soften = lambda q, k: np.convolve(np.pad(q, k, mode="edge"), np.ones(2 * k + 1) / (2 * k + 1), mode="valid")
    half, height = soften(half, 3), soften(height, 3)
    half[[0, -1]], height[[0, -1]] = 0.12, [0.2, 0.7]
    m = 34
    a = np.arange(m) / m * 2 * np.pi
    c, s = np.cos(a), np.sin(a)
    c, s = np.sign(c) * np.abs(c) ** (2 / 2.5), np.sign(s) * np.abs(s) ** (2 / 2.5)
    x, z = half[:, None] * c, height[:, None] * (0.5 + 0.5 * s)
    pts = np.stack([path[:, None, 0] + side[:, None, 0] * x, path[:, None, 1] + side[:, None, 1] * x, z], -1)
    faces = sl.grid_faces(len(ys), m, wrap_v=True)
    n = sl.vertex_normals(pts.reshape(-1, 3), faces).reshape(pts.shape)
    if (n[..., 2] * np.sign(s)).sum() < 0:
        n, faces = -n, faces[:, ::-1]
    # Seams every hand's width, where the stuffing was tied off, with small puckers.
    grooves = np.arange(14.0, along[-1] - 14.0, 12.5)
    d = np.min(np.abs(along[:, None] - grooves[None]), axis=1)
    pucker = np.exp(-((d / 1.5) ** 2))[:, None] * np.cos(a * 17) * 0.07
    groove = 0.42 * np.exp(-((d / 0.5) ** 2))[:, None]
    lumps = 0.16 * sl.fbm(pts / 6.0, 2, seed=5)
    free = sl.smoothstep(0.0, 0.6, z)
    pts = pts + n * ((lumps + pucker - groove) * free)[..., None]
    pts = pile(pts.reshape(-1, 3), n.reshape(-1, 3), 9, amount=0.12)
    pts[:, 2] = np.maximum(pts[:, 2], 0.02)
    # The belly is another cloth, joined low on both sides.
    ring = faces.min(axis=1) // m
    column = np.arange(len(faces)) % m
    low = (s[column] < -0.55).astype(int)
    band = ((np.searchsorted(grooves, along[ring]) % 4) == 2) & (along[ring] > 30) & (along[ring] < along[-1] - 30)
    slots = np.where(low == 1, 1, np.where(band, 2, 0))
    body = sl.make_mesh("Snake", pts, faces, face_slots=([("Plush", green), ("Canvas", cream), ("Plush", yellow)], slots))
    body = sl.weld(body, 1e-3)
    # The cloth is laid out along the snake, so the nap follows the curves.
    tk.uv_cm(body)
    parts = [body]
    # Felt diamonds along the back.
    for k, q in enumerate(grooves[2:-1]):
        at = q + 6.25
        if (np.searchsorted(grooves, at) % 4) == 2 or at > along[-1] - 24:
            continue
        i = int(np.argmin(np.abs(along - at)))
        diamond = sl.flat_shape("Diamond", np.array([(0, 3.4), (2.3, 0), (0, -3.4), (-2.3, 0)]), 0.14, "Canvas", yellow, edge=0.9)
        parts.append(sl.project(diamond, body, (*path[i], 20.0), (*side[i], 0.0), (*tangent[i], 0.0), 0.0))
        for q0, q1 in (((0, 3.0), (2.0, 0)), ((2.0, 0), (0, -3.0)), ((0, -3.0), (-2.0, 0)), ((-2.0, 0), (0, 3.0))):
            t = np.linspace(0, 1, 6)[:, None]
            line = np.array(q0) * (1 - t) + np.array(q1) * t
            world = path[i] + side[i] * line[:, :1] + tangent[i] * line[:, 1:]
            parts.append(thread_on([body, parts[-1]] if len(parts) else body, np.column_stack([world, np.full(6, 20.0)]), (0, 0, -1), "#8a5d12", count=14, length=0.5, gap=0.3, thick=0.1))
    # Head: button eyes on felt spots, wide smile, forked tongue.
    i = int(np.argmin(np.abs(ys - 61.0)))
    for sign in (-1, 1):
        spot = path[i] + side[i] * sign * 5.0
        felt = sl.flat_shape("EyeSpot", sl.disc(1.9, 22), 0.14, "Canvas", cream, edge=0.8)
        out = np.array([side[i][0] * sign * 0.75, side[i][1] * sign * 0.75, 1.0])
        out /= np.linalg.norm(out)
        right = np.array([tangent[i][0], tangent[i][1], 0.0])
        parts.append(sl.project(felt, body, np.array([*spot, 3.0]), right, np.cross(out, right), 0.0))
        parts += button_eye(body, np.array([*spot, 3.0]) + out * 12.0, -out, 1.15)
    j = int(np.argmin(np.abs(ys - 69.0)))
    smile = []
    for q in np.linspace(-1, 1, 13):
        k = int(np.argmin(np.abs(ys - (68.6 - 5.0 * abs(q) ** 1.6))))
        smile.append([*(path[k] + side[k] * q * (half[k] + 3.0)), 1.15 + 0.8 * abs(q) ** 1.5])
    smile = np.array(smile)
    centre = np.array([*path[int(np.argmin(np.abs(ys - 62.0)))], 1.4])
    p, q_n = sl.cast(body, sl.spline(smile + (smile - centre) * 0.4, 40), centre - sl.spline(smile + (smile - centre) * 0.4, 40))
    parts.append(sl.tube_object("Smile", p + q_n * 0.05, 0.17, 6, "Canvas", BLACK))
    base, fwd, sid = path[j] + tangent[j] * 0.6, tangent[j], side[j]
    tongue = np.array([(-0.7, 0), (0.7, 0), (0.75, 4.6), (2.2, 7.4), (1.3, 7.7), (0.0, 5.6), (-1.3, 7.7), (-2.2, 7.4), (-0.75, 4.6)])
    felt = sl.flat_shape("Tongue", tongue, 0.18, "Canvas", red, edge=0.7)
    v = sl.vertices(felt)
    world = base + sid * v[:, :1] + fwd * v[:, 1:2]
    sl.set_vertices(felt, np.column_stack([world, 1.0 * np.exp(-((v[:, 1] / 3.0) ** 2)) + 0.03 + v[:, 2] + 0.35 * sl.smoothstep(5.2, 7.7, v[:, 1])]))
    parts.append(felt)
    label = sl.ribbon_object("Label", [(*(path[18] - side[18] * (half[18] - 0.4)), 0.9), (*(path[18] - side[18] * (half[18] + 1.4)), 0.5), (*(path[18] - side[18] * (half[18] + 2.6)), 0.06)], (*tangent[18], 0.0), 2.2, 0.08, "Canvas", "#f7f4ec")
    parts.append(label)
    sl.top_solid([body], "Fabric", 1.1, 2)
    finish("snake", parts, [((52, -104, 40), (0, -8, 0), 40), ((20, 104, 14), (4, 52, 1), 36), ((-22, -92, 7), (-8, -30, 1.5), 40)])


def whale():
    sl.start()
    blue, cream, dark, pink = "#4f7fa6", "#efe8d6", "#2c4a66", "#e58f86"
    ys = np.linspace(-36.0, 25.2, 78)
    marks = [-36, -33, -28, -20, -10, 0, 8, 14, 19, 22.5, 24.4, 25.2]
    half = np.interp(ys, marks, [2.6, 3.0, 4.2, 6.6, 9.6, 11.6, 12.3, 12.2, 11.0, 8.6, 5.0, 0.3])
    top = np.interp(ys, marks, [0.5, 0.75, 1.75, 4.2, 8.4, 12.8, 15.2, 16.0, 15.3, 13.2, 10.4, 7.6])
    low = np.interp(ys, marks, [0, 0, 0, 0, 0, 0, 0, 0, 0.6, 2.4, 4.8, 7.2])
    soften = lambda q, k: np.convolve(np.pad(q, k, mode="edge"), np.ones(2 * k + 1) / (2 * k + 1), mode="valid")
    half[1:-1], top[1:-1], low[1:-1] = soften(half, 2)[1:-1], soften(top, 2)[1:-1], soften(low, 1)[1:-1]
    m = 46
    a = np.arange(m) / m * 2 * np.pi
    c, s = np.cos(a), np.sin(a)
    c, s = np.sign(c) * np.abs(c) ** (2 / 2.45), np.sign(s) * np.abs(s) ** (2 / 2.45)
    pts = np.stack([half[:, None] * c, np.repeat(ys[:, None], m, 1), (low + top)[:, None] / 2 + (top - low)[:, None] / 2 * s], -1)
    faces = sl.grid_faces(len(ys), m, wrap_v=True)
    n = sl.vertex_normals(pts.reshape(-1, 3), faces).reshape(pts.shape)
    if (n[..., 2] * np.sign(s)).sum() < 0:
        n, faces = -n, faces[:, ::-1]
    n[-1] = [0, 1, 0]
    # Seam along the back, and where back and belly meet; the belly has the long grooves of a whale.
    edge = int(np.argmin(np.abs(s + 0.3) + (c < 0) * 9.0))  # the column of points where the two cloths meet
    join = np.abs(pts[..., 2] - pts[:, edge, 2][:, None])
    back = np.abs(pts[..., 0])
    move = -0.30 * np.exp(-((back / 0.4) ** 2)) * (s > 0) - 0.38 * np.exp(-((join / 0.45) ** 2)) * (np.abs(c) > 0.3)
    move += 0.07 * np.cos(ys[:, None] * 3.6) * (np.exp(-((back / 1.4) ** 2)) * (s > 0) + np.exp(-((join / 1.3) ** 2)))
    belly = np.broadcast_to(s <= s[edge] + 1e-6, pts.shape[:2])
    move -= belly * 0.26 * (0.5 + 0.5 * np.cos(a * 23)) * sl.smoothstep(-14, -2, ys)[:, None]
    move += 0.25 * sl.fbm(pts / 7.0, 2, seed=5)
    pts = pts + n * (move * sl.smoothstep(0.0, 1.0, top - low)[:, None])[..., None]
    pts = pile(pts.reshape(-1, 3), n.reshape(-1, 3), 9, amount=0.12)
    pts[:, 2] = np.maximum(pts[:, 2], 0.02)
    slots = np.where(belly.reshape(-1)[faces].all(axis=1), 1, 0)
    body = sl.weld(sl.make_mesh("Whale", pts, faces, face_slots=([("Plush", blue), ("Canvas", cream)], slots)), 1e-3)
    tk.uv_cm(body)
    parts = [body]

    def flat_fin(name, outline, puff, place, color=blue):
        """A flat stuffed fin: thick in the middle, sewn at the edge."""
        top_ = sl.flat_shape(name, outline, 0.3, "Plush", color, edge=1.3)
        v = sl.vertices(top_)
        line = sl.resample(np.asarray(outline, float), 160, closed=True)
        d = np.sqrt(((v[:, None, :2] - line[None]) ** 2).sum(-1)).min(axis=1)
        swell = puff * sl.smoothstep(0.0, 3.2, d)
        v[:, 2] = np.where(v[:, 2] > 0.15, 0.3 + swell, 0.0 - 0.25 * swell)
        sl.set_vertices(top_, place(v))
        tk.uv_cm(top_)
        return top_

    # Tail flukes lie on the floor; the way up goes between them.
    fluke = sl.spline(np.array([(0.0, 3.4), (4.6, 2.6), (10.5, 0.2), (14.6, -5.4), (13.4, -7.4), (7.6, -5.6), (2.4, -4.0), (0.0, -2.2), (-2.4, -4.0), (-7.6, -5.6), (-13.4, -7.4), (-14.6, -5.4),
                                (-10.5, 0.2), (-4.6, 2.6), (0.0, 3.4)]), 97)[:-1]
    parts.append(flat_fin("Fluke", fluke, 0.8, lambda v: np.column_stack([v[:, 0], v[:, 1] - 35.6, np.maximum(v[:, 2], 0) + 0.02])))
    flipper = sl.spline(np.array([(0.0, 0.0), (4.4, 1.4), (10.0, 0.0), (15.0, -4.4), (16.0, -7.4), (13.4, -8.0), (7.4, -6.6), (1.4, -5.6), (0.0, 0.0)]), 81)[:-1]
    for side in (-1, 1):
        def place(v, side=side):
            x, y, z = v[:, 0], v[:, 1], v[:, 2]
            sink = 4.4 * np.exp(-((x / 5.2) ** 2))
            return np.column_stack([side * (10.2 + 0.94 * x), 7.5 + y, z + sink + 0.05])
        fin = flat_fin("Flipper", flipper, 1.0, place)
        parts.append(sl.recalc(fin))
        spot = np.array([side * 30.0, 16.0, 9.6])
        inwards = np.array([-side * 1.0, -0.22, 0.0])
        felt = sl.flat_shape("EyeSpot", sl.disc(1.9, 24), 0.14, "Canvas", cream, edge=0.8)
        parts.append(sl.project(felt, body, spot + inwards * 10, np.cross([0, 0, 1.0], -inwards), (0, 0, 1.0), 0.0))
        parts += button_eye(body, spot, inwards, 1.2)
        cheek = sl.flat_shape("Cheek", sl.disc(1.5, 20), 0.1, "Canvas", pink, edge=0.8)
        parts.append(sl.project(cheek, body, spot + inwards * 10 + [0, 3.4, -2.8], np.cross([0, 0, 1.0], -inwards), (0, 0, 1.0), 0.0))
    # Smile: an embroidered line where the belly begins.
    b = np.linspace(-0.86, 0.86, 40)
    smile = np.stack([26.0 * np.sin(b), 6.0 + 28.0 * np.cos(b), 6.0 + 1.5 * np.abs(b) ** 2.2], -1)
    p, q = sl.cast(body, smile, np.stack([-np.sin(b), -np.cos(b), 0 * b], -1))
    parts.append(sl.tube_object("Smile", p + q * 0.06, 0.2, 6, "Canvas", BLACK))
    parts.append(thread_on(body, [(0, -26.0, 30), (0, 0, 40), (0, 20.0, 40)], (0, 0, -1), dark, count=90, length=0.7, gap=0.6, thick=0.12))
    # Blowhole, a felt star patch, the label.
    hole = sl.flat_shape("Blowhole", sl.disc(1.0, 18, 0.7), 0.12, "Canvas", dark, edge=0.7)
    parts.append(sl.project(hole, body, (0.0, 14.5, 40), (1, 0, 0), (0, 1, 0), 0.02))
    star = sl.flat_shape("Star", sl.star(5, 2.2, 1.1, 12), 0.14, "Canvas", "#f2c33d", edge=0.8)
    parts.append(sl.project(star, body, (8.2, 3.0, 11.5), (1, 0, -0.7), (0, 1, 0), 0.0))
    parts.append(sl.ribbon_object("Label", [(-9.4, -13.0, 2.6), (-11.4, -13.4, 1.6), (-12.6, -13.6, 0.1)], (0, 1, 0), 2.6, 0.08, "Canvas", "#f7f4ec"))
    sl.top_solid([body], "Fabric", 1.4, 2, core=0.5)
    sl.top_solid([o for o in parts if o.name.startswith(("Fluke", "Flipper"))], "Fabric", 1.6, 1, tag="fins")
    finish("whale", parts, [((56, -70, 36), (0, -4, 5), 36), ((44, 58, 14), (0, 4, 6), 34), ((4, -84, 8), (0, 0, 7), 32)])


ITEMS = {f.__name__: f for f in (bear, snake, whale)}


def main():
    wanted = [a for a in sys.argv if a in ITEMS]
    for name in wanted or ITEMS:
        ITEMS[name]()


if __name__ == "__main__":
    main()
