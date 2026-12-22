# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""A worn pair of sneakers, 25 cm long, our own design ("Orbit 64").

* `sneaker_ramp`: stands on the floor, stuffed with a sock. Its insole was taken out to dry and leans on the
  toe: a ramp from the floor over the laces to the heel, 9 cm up.
* `sneaker_side`: the other one, tipped over; its mouth is a small cave and the sole a wall.

Toe = +Y in Blender = -Z in the game. `tools/game model soft/sneaker --preview`
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy  # noqa: E402
import numpy as np  # noqa: E402

import footwear as fw  # noqa: E402
import softlib as sl  # noqa: E402

tk = sl.tk

MESH = "#d9482b"  # the cloth of the upper
SUEDE = "#23324a"
ACCENT = "#f2b632"
FOAM = "#f1ece0"
GUM = "#a8672f"
THREAD = "#f3e6c8"
LACE = "#f6f1e4"
LINING = "#2b3a52"


def spring(y):
    """Toe and heel curve up from the floor."""
    y = np.asarray(y, float)
    return 0.0125 * np.maximum(y - 4.5, 0.0) ** 2 + 0.03 * np.maximum(-9.5 - y, 0.0) ** 2


# p, sole outline (x, y), opening (x, y, z), start direction, end direction. Right shoe: +X is the outside.
ROWS = [
    (0.000, (0.15, -11.9), (0.10, -11.4, 9.7), (0.0, -2.6, 6.5), (0.0, -0.2, 5.0)),
    (0.040, (1.75, -11.5), (1.35, -11.0, 9.3), (0.9, -2.0, 6.5), (0.1, -0.2, 5.0)),
    (0.090, (2.85, -9.8), (2.25, -9.6, 8.2), (1.6, -0.7, 6.0), (-0.4, 0.0, 5.0)),
    (0.160, (3.15, -6.4), (2.60, -6.4, 7.0), (1.7, 0.0, 5.4), (-0.7, 0.0, 4.4)),
    (0.240, (3.25, -2.4), (2.55, -2.9, 7.4), (1.8, 0.0, 5.8), (-1.6, 0.0, 4.6)),
    (0.300, (3.60, 0.6), (2.05, -0.3, 8.7), (1.9, 0.0, 6.2), (-4.0, -0.4, 4.4)),
    (0.350, (4.00, 3.2), (1.75, 1.9, 8.15), (2.0, 0.0, 6.0), (-5.0, -0.9, 3.2)),
    (0.400, (4.15, 5.8), (1.50, 4.2, 7.15), (2.0, 0.2, 5.6), (-5.2, -1.6, 2.6)),
    (0.445, (3.40, 8.9), (1.20, 5.9, 6.30), (1.8, 1.2, 5.2), (-4.0, -3.4, 2.4)),
    (0.475, (1.90, 10.9), (0.70, 6.75, 5.90), (0.8, 2.3, 5.0), (-1.8, -5.0, 2.2)),
    (0.500, (-0.30, 11.6), (0.00, 7.00, 5.80), (0.0, 2.8, 5.0), (0.0, -5.4, 2.2)),
    (0.525, (-2.10, 11.0), (-0.70, 6.75, 5.90), (-0.8, 2.4, 5.0), (1.8, -5.0, 2.2)),
    (0.560, (-3.45, 9.0), (-1.20, 5.9, 6.35), (-1.6, 1.3, 5.2), (4.0, -3.4, 2.4)),
    (0.605, (-3.90, 5.9), (-1.50, 4.2, 7.25), (-1.8, 0.2, 5.8), (5.0, -1.4, 2.8)),
    (0.655, (-3.45, 3.0), (-1.75, 1.9, 8.30), (-1.6, 0.0, 6.4), (4.6, -0.7, 3.4)),
    (0.705, (-2.80, 0.3), (-2.05, -0.3, 8.9), (-1.2, 0.0, 6.8), (3.4, -0.3, 4.6)),
    (0.765, (-2.50, -2.6), (-2.45, -2.9, 7.7), (-1.0, 0.0, 6.2), (1.2, 0.0, 4.6)),
    (0.840, (-2.70, -6.4), (-2.50, -6.4, 7.3), (-1.3, 0.0, 5.6), (0.6, 0.0, 4.4)),
    (0.910, (-2.55, -9.8), (-2.15, -9.6, 8.3), (-1.5, -0.7, 6.0), (0.4, 0.0, 5.0)),
    (0.960, (-1.45, -11.5), (-1.20, -11.0, 9.3), (-0.8, -2.0, 6.5), (-0.1, -0.2, 5.0)),
]
FEATHER = 2.1  # height where the upper sinks into the midsole
EYELETS = (0.306, 0.338, 0.370, 0.402, 0.434)


def make_upper():
    rows = []
    for p, low, high, t0, t1 in ROWS:
        rows.append((p, (low[0], low[1], FEATHER + spring(low[1])), high, t0, t1))
    return fw.Upper(rows)


def tongue_centre(y):
    """Height of the middle of the tongue, front to back."""
    return np.interp(y, [-2.6, -1.8, -0.6, 1.5, 4.2, 6.6, 8.4], [12.0, 11.3, 10.2, 9.05, 7.75, 6.35, 5.3])


def tongue_height(x, y):
    return tongue_centre(y) - 0.10 * np.asarray(x, float) ** 2


def tongue(laid_back):
    """The padded tongue with a woven label. `laid_back` bends its tip down over the stuffed sock."""
    ys = np.linspace(8.3, -2.6, 30)
    half = np.interp(ys, [-2.6, -2.2, -1.0, 2.0, 6.0, 8.3], [1.7, 2.15, 2.4, 2.2, 1.7, 1.2])
    across = np.linspace(-1, 1, 15)
    x = half[:, None] * across[None]
    y = np.repeat(ys[:, None], 15, axis=1)
    z = tongue_height(x, y)
    if laid_back:
        z = z - 1.5 * sl.smoothstep(1.2, -2.6, y) ** 1.2
    grid = np.stack([x, y, z], -1).reshape(-1, 3)
    faces = sl.grid_faces(30, 15)
    if sl.vertex_normals(grid, faces)[:, 2].mean() < 0:
        faces = faces[:, ::-1]
    rim = np.minimum.reduce([1 - np.abs(across)[None].repeat(30, 0), np.linspace(1, 0, 30)[:, None].repeat(15, 1) * 5.0])
    pad = 0.12 + 0.30 * sl.smoothstep(0.0, 0.35, rim).reshape(-1)
    pad = pad * (0.5 + 0.5 * sl.smoothstep(4.0, 0.0, grid[:, 1]))
    verts, faces, front = sl.thicken(grid, faces, pad, pad * 0.8)
    slots = np.zeros(len(faces), int)
    slots[(faces >= front).all(axis=1)] = 1
    body = sl.make_mesh("Tongue", verts, faces, face_slots=([("Canvas", MESH), ("Terry", LINING)], slots))
    tk.uv_cm(body)

    def on_tongue(points):
        """(across, along from the tip, out) to the surface."""
        points = np.asarray(points, float)
        py = -2.6 + points[:, 1]
        pz = tongue_height(points[:, 0], py) + (-1.5 * sl.smoothstep(1.2, -2.6, py) ** 1.2 if laid_back else 0.0)
        e = 0.05
        dz = (tongue_height(points[:, 0], py + e) + (-1.5 * sl.smoothstep(1.2, -2.6, py + e) ** 1.2 if laid_back else 0.0) - pz) / e
        n = np.stack([0.2 * points[:, 0], -dz, np.ones(len(py))], -1)
        n /= np.linalg.norm(n, axis=1, keepdims=True)
        return np.stack([points[:, 0], py, pz], -1) + n * (points[:, 2:3] + 0.38), n

    parts = [body]
    ring = sl.rounded_rect(1.25, 0.85, 0.2, 0.0, 40)[:, :2]
    loops = [np.column_stack([ring * k + [0, 1.55], np.full(40, o)]) for k, o in ((1.0, 0.0), (1.0, 0.07), (0.95, 0.12), (0.5, 0.12))]
    verts, faces = sl.skin(np.array(loops), last_cap=True)
    label = sl.make_mesh("Label", on_tongue(verts)[0], faces, "Canvas", ACCENT)
    tk.uv_cm(sl.recalc_up(label))
    parts.append(label)
    parts.append(raised_text("64", 1.15, lambda v: on_tongue(np.column_stack([v[:, 0], 1.55 + v[:, 1], 0.12 + v[:, 2]]))[0], "Canvas", SUEDE))
    return parts


def raised_text(body, size, place, slot, color, depth=0.1):
    """Embossed letters: flat text (x right, y up, z out) sent through `place`."""
    curve = bpy.data.curves.new("Text", "FONT")
    curve.body, curve.size, curve.extrude = body, size, depth / 2
    curve.align_x, curve.align_y, curve.resolution_u = "CENTER", "CENTER", 2
    curve.offset = 0.03  # a bolder stroke
    obj = bpy.data.objects.new("Text", curve)
    bpy.context.scene.collection.objects.link(obj)
    obj = tk.paint(tk.to_mesh(obj), slot, color)
    # Keep the letters bold and fine enough to follow the surface.
    v = sl.vertices(obj)
    v[:, 2] += depth * 0.35
    sl.set_vertices(obj, place(v))
    tk.uv_cm(obj)
    return obj


def lace_end(start, normal, points):
    """The loose end of a lace from its eyelet through `points`, with a plastic tip."""
    path = sl.spline(np.vstack([start - normal * 0.4, start + normal * 0.25, points]), 60)
    return [
        sl.ribbon_object("LaceEnd", path[:-3], (0.0, 1.0, 0.25), 0.62, 0.15, "Canvas", LACE),
        sl.tube_object("Aglet", path[-5:], 0.17, 8, "ColorPlastic", ACCENT),
    ]


def laces(upper):
    """Criss-cross laces. Returns the parts and where the loose ends start: ((point, normal), same)."""
    parts = []
    lateral = upper.at(np.array(EYELETS), np.full(5, 0.90), 0.22)
    medial = upper.at(1.0 - np.array(EYELETS) + 0.008, np.full(5, 0.90), 0.22)
    normals = [upper.normal(np.array(EYELETS), np.full(5, 0.90)), upper.normal(1.0 - np.array(EYELETS) + 0.008, np.full(5, 0.90))]
    for i in range(5):
        for side, spot in enumerate((lateral, medial)):
            parts.append(fw.eyelet("Eyelet", spot[i] - normals[side][i] * 0.05, normals[side][i], 0.27, 0.085, "BrushedSteel"))

    def across(a, na, b, nb, lift):
        t = np.linspace(0, 1, 19)[:, None]
        path = a + (b - a) * t
        above = tongue_height(path[:, 0], path[:, 1]) + 0.42 + lift * np.exp(-(((t[:, 0] - 0.5) / 0.2) ** 2))
        path[:, 2] = np.maximum(path[:, 2], above)
        for _ in range(3):
            path[1:-1, 2] = np.maximum(0.25 * path[:-2, 2] + 0.5 * path[1:-1, 2] + 0.25 * path[2:, 2], above[1:-1])
        path = np.vstack([a - na * 0.45, path, b - nb * 0.45])
        sideways = np.cross(b - a, [0.0, 0.3, 1.0])
        return sl.ribbon_object("Lace", path, sideways, 0.62, 0.15, "Canvas", LACE)

    for i in range(4):
        parts.append(across(lateral[i], normals[0][i], medial[i + 1], normals[1][i + 1], 0.0))
        parts.append(across(medial[i], normals[1][i], lateral[i + 1], normals[0][i + 1], 0.2))
    parts.append(across(lateral[4], normals[0][4], medial[4], normals[1][4], 0.0))
    return parts, ((lateral[0], normals[0][0]), (medial[0], normals[1][0]))


def body(laid_back):
    """All parts of the right shoe in its standing pose."""
    upper = make_upper()
    parts = [
        upper.shell(
            "Shell", "Canvas", MESH, across=12, around=100, inner=0.22, puff=lambda p: 0.42 * sl.smoothstep(0.31, 0.2, np.minimum(p, 1 - p)),
            lining=("Terry", LINING),
        )
    ]
    add = lambda made: parts.extend(made)
    suede = dict(slot="ColorLeather", color=SUEDE, stitch=THREAD)
    # Mudguard around the toe.
    add(upper.patch("Mudguard", (
        [(0.325, 0.02), (0.41, 0.02), (0.5, 0.02), (0.59, 0.02), (0.675, 0.02)],
        [(0.675, 0.02), (0.675, 0.13)],
        [(0.325, 0.13), (0.40, 0.22), (0.45, 0.36), (0.5, 0.42), (0.55, 0.36), (0.60, 0.22), (0.675, 0.13)],
        [(0.325, 0.02), (0.325, 0.13)]), thick=0.17, count=(64, 9), **suede))
    # Eyestay: both rows of eyelets and the front of the opening in one piece.
    add(upper.patch("Eyestay", (
        [(0.272, 0.66), (0.32, 0.74), (0.40, 0.76), (0.46, 0.74), (0.5, 0.72), (0.54, 0.74), (0.60, 0.76), (0.68, 0.74), (0.728, 0.66)],
        [(0.728, 0.66), (0.712, 0.985)],
        [(0.288, 0.985), (0.40, 0.985), (0.5, 0.985), (0.60, 0.985), (0.712, 0.985)],
        [(0.272, 0.66), (0.288, 0.985)]), thick=0.18, count=(76, 9), **suede))
    # Heel counter.
    add(upper.patch("Counter", (
        [(-0.135, 0.02), (0.0, 0.02), (0.135, 0.02)],
        [(0.135, 0.02), (0.125, 0.30)],
        [(-0.125, 0.30), (-0.07, 0.56), (0.0, 0.62), (0.07, 0.56), (0.125, 0.30)],
        [(-0.135, 0.02), (-0.125, 0.30)]), thick=0.17, count=(40, 12), **suede))
    # Heel tab with the number.
    add(upper.patch("HeelTab", (
        [(-0.036, 0.52), (0.0, 0.50), (0.036, 0.52)], [(0.036, 0.52), (0.030, 0.97)],
        [(-0.030, 0.97), (0.0, 0.975), (0.030, 0.97)], [(-0.036, 0.52), (-0.030, 0.97)]),
        "ColorLeather", ACCENT, thick=0.17, count=(14, 14), stitch=THREAD, seams=0.22, base=0.17))
    parts.append(raised_text("64", 1.7, lambda v: upper.at(v[:, 0] / 56.0, 0.73 + v[:, 1] / 9.6, 0.36 + v[:, 2]), "ColorPlastic", FOAM, 0.12))
    for mirror in (False, True):
        side = (lambda q: [(1.0 - p, h) for p, h in q]) if mirror else (lambda q: q)
        # Strap from the eyelets down to the sole.
        add(upper.patch("Strap", (side([(0.215, 0.02), (0.275, 0.02)]), side([(0.275, 0.02), (0.277, 0.4), (0.300, 0.72)]),
                                  side([(0.262, 0.72), (0.300, 0.72)]), side([(0.215, 0.02), (0.236, 0.4), (0.262, 0.72)])),
            thick=0.13, count=(9, 22), **suede))
        # A planet with two trails.
        for h0, p0, p1, width in ((0.50, 0.150, 0.232, 0.052), (0.34, 0.165, 0.224, 0.046)):
            add(upper.patch("Trail", (side([(p0, h0 - width * 0.2), (p1, h0 - width)]), side([(p1, h0 - width), (p1, h0 + width)]),
                                      side([(p0, h0 + width * 0.2), (p1, h0 + width)]), side([(p0, h0 - width * 0.2), (p0, h0 + width * 0.2)])),
                "ColorLeather", ACCENT, thick=0.14, count=(16, 7), base=0.0))
        a = np.linspace(0, 2 * np.pi, 33)[:-1]
        middle = (0.2515, 0.42)
        ring = np.array([side([(middle[0] + 1.05 * np.cos(q) / 58.0, middle[1] + 1.05 * np.sin(q) / 7.6)])[0] for q in a])
        loops = [upper.at(np.array(side([middle]))[0, 0] + (ring[:, 0] - np.array(side([middle]))[0, 0]) * k,
                          middle[1] + (ring[:, 1] - middle[1]) * k, np.full(32, o)) for k, o in ((1.0, 0.05), (1.0, 0.24), (0.93, 0.3), (0.45, 0.3))]
        verts, faces = sl.skin(np.array(loops), last_cap=True)
        disc = sl.make_mesh("Planet", verts, faces, "ColorLeather", ACCENT)
        sl.face_away(disc, upper.at(np.array(side([middle]))[0, 0], np.array(middle[1]), -1.0))
        tk.uv_cm(disc)
        parts.append(disc)
    parts += tongue(laid_back)
    laced, ends = laces(upper)
    parts += laced

    line = upper.sole(np.linspace(0, 1, 96, endpoint=False))[:, :2]
    foam, gum, groove = 0, 1, 2
    levels = [
        (0.28, -0.35, gum), (0.30, -0.02, gum), (0.42, 0.14, gum), (0.78, 0.17, gum), (0.84, 0.06, groove), (0.90, 0.06, foam), (0.98, 0.25, foam),
        (1.32, 0.33, foam), (1.36, 0.27, foam), (1.42, 0.27, foam), (1.46, 0.33, foam), (1.78, 0.32, foam), (1.82, 0.25, foam), (1.88, 0.25, foam),
        (1.92, 0.30, foam), (2.18, 0.24, foam), (2.34, 0.12, foam), (2.40, -0.05, foam), (2.38, -0.6, foam),
    ]
    parts.append(fw.sole("Sole", line, levels, spring, None, None, [("SneakerRubber", FOAM), ("SneakerRubber", GUM), ("SneakerRubber", SUEDE)]))
    parts.append(fw.tread("Tread", line, spring, "SneakerRubber", GUM, z=0.29))
    # Rubber bumper at the toe.
    parts += upper.patch("Bumper", (
        [(0.43, -0.02), (0.5, -0.02), (0.57, -0.02)], [(0.57, -0.02), (0.565, 0.10)],
        [(0.435, 0.10), (0.47, 0.17), (0.5, 0.19), (0.53, 0.17), (0.565, 0.10)], [(0.43, -0.02), (0.435, 0.10)]),
        "SneakerRubber", FOAM, thick=0.2, count=(30, 6), base=0.15)
    return upper, parts, line, ends


def insole(line, name="Insole"):
    """The thin foam sole that lies in the shoe."""
    ring = fw.offset_line(line, -0.45)
    steps = [(0.0, -0.12), (0.04, 0.0), (0.38, 0.0), (0.45, -0.1), (0.45, -0.6), (0.45, -1.5), (0.45, -2.6)]
    loops = [np.column_stack([fw.offset_line(ring, o), np.full(len(ring), z)]) for z, o in steps]
    verts, faces = sl.skin(np.array(loops), first_cap=True, last_cap=True)
    slots = np.where((np.arange(len(faces)) < 3 * len(ring)) | (np.arange(len(faces)) == len(faces) - 2), 1, 0)
    obj = sl.make_mesh(name, verts, faces, face_slots=([("Terry", "#8fa7bd"), ("SneakerRubber", "#e8a13a")], slots))
    tk.uv_cm(obj)
    return obj


def stuffing(upper, crown=0.7):
    """A sock pushed into the shoe: fills the opening, so nothing can fall in."""
    p = np.linspace(0, 1, 64, endpoint=False)
    rim = upper.at(p, np.full(64, 0.97), -0.30)
    middle = np.array([0.0, -5.6])
    loops = []
    for k in np.linspace(0, 1, 13):
        ring = rim.copy()
        ring[:, :2] = middle + (rim[:, :2] - middle) * (1 - k * 0.97)
        mound = rim[:, 2] * (1 - k) + 8.6 * k
        ring[:, 2] = mound - 1.3 * (1 - k) ** 3 + crown * np.sin(np.pi * 0.5 * min(1.0, k * 1.6))
        loops.append(ring)
    loops = np.array(loops)
    flat = loops[..., :2]
    fold = sl.ridged(np.concatenate([flat / [2.6, 3.6] + [3.0, 1.0], 0 * flat[..., :1]], -1), 2, seed=12)
    small = sl.fbm(np.concatenate([flat / 1.1, 0 * flat[..., :1] + 4.0], -1), 2, seed=3)
    keep = sl.smoothstep(0.0, 0.2, np.linspace(0, 1, 13))[:, None]
    loops[..., 2] += (0.75 * (fold - 0.45) + 0.12 * small) * keep
    loops[..., 2] = np.minimum(loops[..., 2], 10.2)
    verts, faces = sl.skin(loops, last_cap=True)
    obj = sl.make_mesh("Sock", verts, faces, "Knit", "#e9e2cf")
    sl.recalc_up(obj)
    sl.set_uv(obj, verts[:, :2] * 1.25)
    return obj


RAMP = [(24.6, 0.05), (23.4, 0.45), (20.0, 1.85), (15.0, 3.95), (11.0, 5.75), (8.0, 7.2), (5.0, 8.65), (2.0, 9.95), (-0.4, 10.7)]


def leaning_insole(line):
    """The insole as a ramp: its length follows the line `RAMP` from the floor over toe and laces."""
    ys, zs = np.array(RAMP).T
    curve = sl.spline(np.column_stack([0 * ys, ys, zs]), 240)
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(curve, axis=0), axis=1))])
    ring = fw.offset_line(line, -0.45)
    rows, across = 40, 9
    y0, y1 = ring[:, 1].min(), ring[:, 1].max()
    # Distance from the heel end, denser at the round ends.
    v = y0 + (y1 - y0) * (0.5 - 0.5 * np.cos(np.linspace(0.02, np.pi - 0.02, rows)))
    left, right = [], []
    for y in v:
        crossing = []
        for a, b in zip(ring, np.roll(ring, -1, axis=0)):
            if (a[1] - y) * (b[1] - y) <= 0 and a[1] != b[1]:
                crossing.append(a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]))
        left.append(min(crossing)), right.append(max(crossing))
    left, right = np.array(left), np.array(right)
    t = np.linspace(0, 1, across)
    x = left[:, None] * (1 - t) + right[:, None] * t
    d = np.repeat((v - y0)[:, None], across, axis=1) * (along[-1] / (y1 - y0))
    cy, cz = np.interp(d, along, curve[:, 1]), np.interp(d, along, curve[:, 2])
    grid = np.stack([x, cy, cz], -1).reshape(-1, 3)
    faces = sl.grid_faces(rows, across)
    if sl.vertex_normals(grid, faces)[:, 2].mean() < 0:
        faces = faces[:, ::-1]
    verts, faces, front = sl.thicken(grid, faces, 0.0, 0.42)
    verts[:, 2] = np.maximum(verts[:, 2], 0.02)
    slots = np.where((faces < front).all(axis=1), 0, 1)
    obj = sl.make_mesh("Insole", verts, faces, face_slots=([("Terry", "#8fa7bd"), ("SneakerRubber", "#e8a13a")], slots))
    obj = tk.soften(obj, 0.09, 2, 50)
    tk.uv_cm(obj)
    return obj


def build_ramp():
    sl.start()
    upper, parts, line, ends = body(True)
    parts.append(stuffing(upper))
    parts.append(leaning_insole(line))
    sl.top_solid([o for o in parts if not o.name.startswith("Text")], "Rubber", step=0.7, rounds=2)
    parts += lace_end(*ends[0], [(4.3, 0.2, 7.0), (5.6, 0.8, 3.4), (6.6, 1.8, 0.7), (7.9, 3.8, 0.12), (8.3, 6.8, 0.1), (6.9, 9.4, 0.1)])
    parts += lace_end(*ends[1], [(-4.1, -0.4, 7.2), (-5.0, -1.0, 3.6), (-5.9, -2.2, 0.7), (-7.2, -4.4, 0.12), (-6.6, -7.4, 0.1)])
    return finish("sneaker_ramp", parts)


def build_side():
    sl.start()
    _, parts, line, ends = body(False)
    parts.append(insole(line))
    turn, up = sl.rest_on_floor(parts, down=(1.0, 0.0, 0.25))
    shift = up + sl.centre(parts)
    # The collision skin is made of the closed parts only, so it has an inside.
    sl.skin_solid([o for o in parts if o.name.startswith(("Shell", "Sole", "Tongue", "Insole"))], "Rubber", voxel=0.4, triangles=2600)
    (low, low_out), (high, high_out) = (((turn @ p) + shift, turn @ n) for p, n in ends)
    # Both ends fall from their eyelets and run out over the floor.
    parts += lace_end(low, low_out, low * [1, 1, 0] + [(1.3, -0.5, 0.5), (2.4, -1.9, 0.1), (3.2, -4.4, 0.1), (2.6, -6.8, 0.1)])
    parts += lace_end(high, high_out, high * [1, 1, 0] + [
        (2.3, 0.2, high[2] - 0.8), (3.2, 0.5, 0.5 * high[2]), (3.7, 0.4, 0.9), (4.7, -0.4, 0.12), (7.0, -2.0, 0.1), (8.7, -1.0, 0.1), (9.2, 1.2, 0.1)])
    return finish("sneaker_side", parts)


def finish(name, parts):
    shoe = tk.join("Sneaker", parts)
    sl.report([shoe], name)
    tk.shade(shoe, 45)
    tk.export("soft/" + name)
    return shoe


def main():
    build_ramp()
    if tk.wants_preview():
        sl.shoot("sneaker_a", (30, 34, 13), (0, 2, 5), 30)
        sl.shoot("sneaker_b", (-26, -20, 9), (0, -2, 5), 32)
        sl.shoot("sneaker_c", (5, 38, 4.5), (0, 6, 5), 32)
    build_side()
    if tk.wants_preview():
        sl.shoot("sneaker_d", (26, -24, 12), (0, 0, 4), 32)
        sl.shoot("sneaker_e", (-28, 10, 14), (0, 0, 4), 32)


if __name__ == "__main__":
    main()
