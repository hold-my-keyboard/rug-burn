# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""A town to drive through: the canvas play mat with streets. `tools/game model soft/playmat --preview`

Everything on it is print: thin flat pieces on layers a fraction of a millimetre apart, all of canvas. The streets are
13 wide, two lanes for cars of this game. Two of them leave the mat in the line that races take over the floor."""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402
from mathutils import Vector  # noqa: E402
from mathutils.geometry import tessellate_polygon  # noqa: E402

import lying  # noqa: E402
import softlib as sl  # noqa: E402

tk = sl.tk
HALF = np.array([56.0, 40.0])
CORNER, THICK, BAND, ROAD = 5.0, 0.4, 1.9, 13.0
# Heights of the print above the mat.
LAWN, SHADE, CURB, ASPHALT, PAINT, ROOF, TOP = 0.03, 0.05, 0.06, 0.09, 0.14, 0.15, 0.18
GRASS, LIGHT, DARK = "#8db465", "#a4c67b", "#76a052"
GREY, STONE, CHALK, SAND = "#5c636d", "#e9dfc9", "#f6f0df", "#dcc79c"
RED, NAVY, MUSTARD, TEAL, WATER, FOAM = "#c04a39", "#2c4366", "#e6ac3c", "#3b8d89", "#6fb0c8", "#a5d3dd"


def curl(p):
    """The corner in the south-east was rolled up for years and never lies flat again. The rim is a little wavy."""
    p = np.array(p, float)
    out = np.array([math.cos(-0.7), math.sin(-0.7)])
    radius, start = 11.0, 59.5
    s = np.maximum(p[:, :2] @ out - start, 0.0)
    a = s / radius
    up = p[:, 2] * np.cos(a)
    p[:, :2] += (radius * np.sin(a) - s - p[:, 2] * np.sin(a))[:, None] * out
    rim = np.min(HALF - np.abs(p[:, :2]), axis=1)
    p[:, 2] = up + radius * (1 - np.cos(a)) + 0.35 * sl.smoothstep(2.4, 0.0, rim) * np.clip(0.4 + sl.fbm(np.column_stack([p[:, :2] / 13.0, 0 * a]), 2, seed=4), 0, 1.4)
    return p


class Print:
    """Collects flat coloured shapes and makes one object of them."""

    def __init__(self):
        self.verts, self.faces, self.slot, self.colors = [], [], [], []

    def add(self, points, faces, color, height):
        base = sum(len(v) for v in self.verts)
        points = np.asarray(points, float)[:, :2]
        self.verts.append(np.column_stack([points, np.full(len(points), THICK + height)]))
        if color not in self.colors:
            self.colors.append(color)
        for f in faces:
            a, b, c = points[f[0]], points[f[1]], points[f[2]]
            f = f if (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0 else f[::-1]
            self.faces.append(tuple(int(i) + base for i in f))
            self.slot.append(self.colors.index(color))

    def shape(self, outline, color, height, at=(0.0, 0.0), turn=0.0):
        c, s = math.cos(turn), math.sin(turn)
        p = np.asarray(outline, float)[:, :2] @ np.array([[c, s], [-s, c]]) + at
        self.add(p, tessellate_polygon([[Vector((x, y, 0.0)) for x, y in p]]), color, height)

    def strip(self, line, width, color, height, closed=False):
        """A band along a line, a little wider or narrower than its neighbours in other layers."""
        line = np.asarray(line, float)[:, :2]
        run = np.roll(line, -1, axis=0) - np.roll(line, 1, axis=0) if closed else np.gradient(line, axis=0)
        side = np.stack([-run[:, 1], run[:, 0]], -1) / np.linalg.norm(run, axis=1, keepdims=True)
        t = np.linspace(-0.5, 0.5, 3 if width > 3 else 2)
        if closed:
            line, side = np.vstack([line, line[:1]]), np.vstack([side, side[:1]])
        p = (line[:, None] + side[:, None] * (t * width)[None, :, None]).reshape(-1, 2)
        self.add(p, sl.grid_faces(len(line), len(t)), color, height)

    def object(self):
        verts = np.vstack(self.verts)
        obj = sl.make_mesh("Print", curl(verts), self.faces, face_slots=([("Canvas", c) for c in self.colors], np.array(self.slot)))
        return sl.set_uv(obj, verts[:, :2])


def rect(w, h):
    return np.array([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)])


def streets(p, lines, crossings):
    """Curb stones under everything, then asphalt, each street on a layer of its own, and broken lines that stop at
    `crossings`. A line that ends where it began is a ring."""
    fine = []
    for line in lines:
        closed = np.linalg.norm(line[0] - line[-1]) < 0.01
        length = np.linalg.norm(np.diff(line, axis=0), axis=1).sum()
        fine.append((sl.resample(line[:-1] if closed else line, max(8, int(length / 1.6)), closed=closed), closed, length))
    for k, (line, closed, _) in enumerate(fine):
        p.strip(line, ROAD + 1.3, STONE, CURB + 0.004 * k, closed)
    for k, (line, closed, _) in enumerate(fine):
        p.strip(line, ROAD, GREY, ASPHALT + 0.007 * k, closed)
    for line, closed, length in fine:
        count = int(length / 5.6)
        points = sl.resample(np.vstack([line, line[:1]]) if closed else line, count * 14)
        for k in range(count):
            dash = points[k * 14 + 3 : k * 14 + 10]
            if all(np.linalg.norm(dash.mean(axis=0) - c) > 9.4 for c in np.asarray(crossings, float)):
                p.strip(dash, 0.55, CHALK, PAINT)


def zebra(p, at, turn):
    c, s = math.cos(turn), math.sin(turn)
    for k in range(6):
        q = (k - 2.5) * 2.05
        p.shape(rect(3.2, 1.05), CHALK, PAINT, (at[0] - s * q, at[1] + c * q), turn)


def house(p, at, w, d, turn, color, dark, chimney=True):
    """Seen from above: two sides of a roof, the chimney, a shadow on the grass."""
    p.shape(rect(w, d) + [0.9, -1.0], DARK, SHADE, at, turn)
    p.shape(rect(w, d / 2) + [0, d / 4], color, ROOF, at, turn)
    p.shape(rect(w, d / 2) - [0, d / 4], dark, ROOF, at, turn)
    p.shape(rect(w + 0.6, 0.5), CHALK, TOP, at, turn)
    if chimney:
        p.shape(rect(1.3, 1.3) + [w * 0.28, d * 0.2], STONE, TOP, at, turn)
        p.shape(rect(0.7, 0.7) + [w * 0.28, d * 0.2], GREY, TOP + 0.02, at, turn)


def tree(p, x, y, r):
    a = np.linspace(0, 2 * np.pi, 28, endpoint=False)
    crown = (1 + 0.09 * np.sin(7 * a + x))[:, None] * np.stack([np.cos(a), np.sin(a)], -1) * r
    p.shape(crown + [0.5, -0.6], DARK, SHADE, (x, y))
    p.shape(crown, "#4f8a4c", ROOF, (x, y))
    p.shape(crown * 0.62 + [-0.12 * r, 0.14 * r], "#6aa55c", TOP, (x, y))


def flower(p, x, y, color):
    for k in range(5):
        a = k * 2 * np.pi / 5 + x
        p.shape(sl.disc(0.42, 10), color, PAINT, (x + 0.52 * math.cos(a), y + 0.52 * math.sin(a)))
    p.shape(sl.disc(0.36, 10), MUSTARD, ROOF, (x, y))


def pitch(p, at, w, h, turn=0.0):
    """A football pitch."""
    c, s = math.cos(turn), math.sin(turn)
    put = lambda x, y: (at[0] + c * x - s * y, at[1] + s * x + c * y)
    p.shape(rect(w + 1.6, h + 1.6), LIGHT, LAWN, at, turn)
    for k in range(4):
        p.shape(rect(w / 8, h), DARK, SHADE, put((k - 1.5) * w / 4, 0), turn)
    corners = sl.resample(np.vstack([rect(w, h), rect(w, h)[:1]]), 60)
    for line in (corners, np.array([(0, -h / 2), (0, h / 2)]), np.vstack([sl.disc(h * 0.17, 24), sl.disc(h * 0.17, 24)[:1]])):
        p.strip([put(*q) for q in np.asarray(line)[:, :2]], 0.3, CHALK, CURB)
    for side in (-1, 1):
        box = np.array([(side * w / 2, -h * 0.22), (side * w * 0.38, -h * 0.22), (side * w * 0.38, h * 0.22), (side * w / 2, h * 0.22)])
        p.strip([put(*q) for q in sl.resample(box, 24)[:, :2]], 0.3, CHALK, CURB)


def pond(p, at):
    a = np.linspace(0, 2 * np.pi, 48, endpoint=False)
    shore = np.stack([np.cos(a), np.sin(a)], -1) * (1 + 0.1 * np.sin(2 * a + 0.6) + 0.06 * np.sin(3 * a))[:, None] * [5.6, 8.2]
    p.shape(shore * 1.14, SAND, SHADE, at)
    p.shape(shore, WATER, ASPHALT, at)
    p.shape(shore * 0.6 + [0.6, 0.9], FOAM, PAINT, at)
    for x, y, r in ((-2.0, -3.4, 0.9), (1.9, -4.4, 0.7), (-2.6, 2.7, 0.8)):
        leaf = np.vstack([[0.0, 0.0], sl.disc(r, 22)[2:]])
        p.shape(leaf, "#5d9a55", ROOF, (at[0] + x, at[1] + y), x)
    # A paper boat.
    p.shape([(-1.7, 0.3), (1.7, 0.3), (0.9, -0.8), (-0.9, -0.8)], CHALK, TOP, (at[0] + 0.9, at[1] + 1.6), 0.3)
    p.shape([(-0.8, 0.3), (0.8, 0.3), (0.0, 1.8)], RED, TOP + 0.02, (at[0] + 0.9, at[1] + 1.6), 0.3)


def parking(p, at, count):
    """Bays for toy cars, 6 wide and 10 long."""
    w = 6.0 * count
    p.shape(rect(w + 1.2, 11.4), STONE, LAWN, at)
    p.shape(rect(w, 10.4), GREY, CURB, at)
    for k in range(count + 1):
        p.shape(rect(0.35, 9.0), CHALK, ASPHALT, (at[0] - w / 2 + 6.0 * k + (0.4 if k == 0 else -0.4 if k == count else 0.0), at[1] + 0.5))


def town():
    p = Print()
    for x, y, rx, ry, turn in ((-40, -26, 13, 9, 0.3), (-20, 34, 16, 4, 0.0), (14, 33, 8, 5, 0.4), (30, -1, 8, 13, 0.0), (18, -34, 24, 4, 0.05), (-46, 21, 6, 12, 0.2)):
        p.shape(sl.disc(1.0, 40) * [rx, ry], LIGHT, LAWN - 0.015, (x, y), turn)
    end = HALF - BAND + 0.4
    main = sl.spline([(-30, -end[1]), (-29.6, -33), (-22, -23), (-13.5, -11), (-8.5, 4), (-5.6, 20), (-5, 32), (-5, end[1])], 80)
    ring = sl.rounded_rect(15.0, 20.0, 9.0, count=90)[:, :2] + [30.0, -1.0]
    ring = np.vstack([ring, ring[:1]])
    link = np.array([(-10.8, -4.0), (15.0, -4.0)])
    west = sl.spline([(-10.4, -2.0), (-22, 3.4), (-38, 6.0), (-end[0], 6.0)], 40)
    north = np.array([(30.0, 19.0), (30.0, end[1])])
    streets(p, (main, link, west, north, ring), [(-10.8, -3.6), (15.0, -4.0), (30.0, 19.0)])
    zebra(p, (1.2, -4.0), 0.0)
    zebra(p, (30.0, 29.0), math.pi / 2)
    zebra(p, (-30.0, 5.2), -0.12)
    # Blocks: north-west with the pitch, west with parking, the park inside the ring, a row of houses in the south.
    pitch(p, (-35.0, 25.4), 27.0, 16.0)
    tree(p, -16.4, 35.2, 2.2)
    house(p, (-17.2, 19.6), 8.0, 7.0, 1.42, RED, "#a23c2e")
    p.shape(rect(5.4, 1.7), SAND, SHADE, (-14.0, 13.4), -0.4)
    parking(p, (-43.0, -9.8), 3)
    house(p, (-46.4, -26.0), 10.0, 7.6, 0.2, TEAL, "#2f7370")
    house(p, (-41.0, -35.0), 6.4, 4.6, 0.1, MUSTARD, "#c98f2a", False)
    for x, y, r in ((-51.6, -34.6, 1.9), (-30.0, -10.4, 2.0), (-33.4, -19.6, 2.3), (-52.4, 14.6, 1.6)):
        tree(p, x, y, r)
    pond(p, (30.0, 0.6))
    for x, y, r in ((23.6, 9.4, 1.6), (36.6, -11.6, 1.9), (24.0, -12.2, 1.4)):
        tree(p, x, y, r)
    for k, (x, y, color, dark) in enumerate(((-8.6, -31.4, NAVY, "#22344f"), (5.2, -33.0, RED, "#a23c2e"), (19.0, -33.6, MUSTARD, "#c98f2a"))):
        house(p, (x, y), 8.6, 6.8, 0.06 * (k - 1), color, dark)
        p.shape(rect(1.5, 2.6 + 0.6 * k), SAND, SHADE, (x + 0.6, y + 4.4))
    for x, y, r in ((-1.8, -35.0, 1.6), (12.4, -30.8, 1.9), (26.6, -35.2, 1.7), (31.0, -31.6, 1.3), (5.2, 14.0, 1.7), (4.6, 7.0, 1.3), (6.0, 24.0, 2.0), (5.0, -13.4, 1.8), (4.4, -21.4, 2.2)):
        tree(p, x, y, r)
    house(p, (14.6, 33.0), 9.0, 7.4, 1.57, TEAL, "#2f7370")
    # The rocket pad in the north-east.
    at = (46.4, 31.6)
    p.shape(sl.disc(6.2, 48), STONE, SHADE, at)
    p.shape(sl.disc(5.6, 48), NAVY, ASPHALT, at)
    p.strip(sl.disc(4.6, 48) + at, 0.4, CHALK, PAINT, closed=True)
    p.shape(sl.star(5, 3.4, 1.5, 9), MUSTARD, ROOF, at)
    for k, (x, y) in enumerate(((-52.4, 34.6), (-50.8, 36.0), (-24.4, 14.0), (-27.0, 14.8), (22.8, 3.0), (37.2, 8.6), (36.6, 6.2), (10.6, -36.2), (0.6, -28.6), (38.6, -33.4), (-36.6, -29.0), (21.6, 36.0), (38.4, 35.0))):
        flower(p, x, y, (CHALK, RED, "#d9738f")[k % 3])
    return p


def playmat():
    sl.start()
    outline = sl.rounded_rect(*HALF, CORNER, count=330)[:, :2]
    cut = lying.Dropped(outline, step=2.4)
    flat, faces = cut.flat, cut.faces
    n = np.tile([0.0, 0.0, 1.0], (len(flat), 1))
    v, f, front = sl.thicken(flat + n * THICK / 2, faces, THICK / 2, THICK / 2, n)
    slots = np.zeros(len(f), int)
    slots[len(faces):] = 1
    body = sl.recalc(sl.set_uv(sl.make_mesh("Mat", curl(v), f, face_slots=([("Canvas", GRASS), ("Canvas", "#8a7f6c")], slots)), v[:, :2]))
    p = town()
    # A bound edge with blanket stitches.
    line = sl.rounded_rect(HALF[0] - BAND / 2 + 0.1, HALF[1] - BAND / 2 + 0.1, CORNER - BAND / 2, count=300)[:, :2]
    p.strip(line, BAND, NAVY, TOP, closed=True)
    run = np.roll(line, -1, axis=0) - np.roll(line, 1, axis=0)
    side = np.stack([-run[:, 1], run[:, 0]], -1) / np.linalg.norm(run, axis=1, keepdims=True)
    for q, m in zip(line[::2], side[::2]):
        p.strip([q - m * BAND * 0.42, q + m * BAND * 0.62], 0.22, MUSTARD, TOP + 0.03)
    parts = [body, p.object()]
    sl.top_solid([body], "Fabric", 2.2, 1, soft_edge=2.0)
    obj = tk.join("Thing", parts)
    sl.report([obj], "playmat")
    tk.shade(obj, 40)
    tk.export("soft/playmat")
    if tk.wants_preview():
        for k, (eye, target, fov) in enumerate((((0, -8, 112), (0, 0, 0), 50), ((-44, -62, 14), (-10, 0, 0), 55), ((70, -66, 9), (30, -10, 0), 50))):
            sl.shoot(f"playmat_{k}", eye, target, fov)


if __name__ == "__main__":
    playmat()
