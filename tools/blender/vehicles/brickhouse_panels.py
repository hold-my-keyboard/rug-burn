# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The sheet metal of Brickhouse: the casting with its openings, hood, doors, spoiler, glass and window trim."""

import math

import numpy as np

import muscle_mesh as mm
import muscle_parts as mp
import toylib as tk
from brickhouse_face import GRILLE, TAIL_PANEL
from brickhouse_shape import (
    ARCH_FRONT, ARCH_REAR, BULGE_FRONT, COARSE, GRID, HEADLINER, SADDLE, SHEET, body, bulge_width, cabin, cabin_top, form, hood,
    shoulder, side, sill, tail, top,
)
from muscle_kit import Piece, block, bolt, can, lathe, letters, on_surface, outward, plate, rbox, screw, sweep, tube
from muscle_surface import skin

# Openings, drawn from the side in (y, z), from the front and rear in (x, z), from the top in (x, y).
WINDOW = mm.outline(
    [(0.70, 1.455), (0.165, 1.80), (-0.80, 1.805), (-1.10, 1.76), (-1.46, 1.545), (-0.84, 1.535), (-0.80, 1.455)],
    [0.0, 0.05, 0.3, 0.2, 0.05, 0.03, 0.0],
)
DOOR = mm.outline(
    [(0.86, 1.465), (0.90, 1.30), (0.84, 0.52), (-0.80, 0.52), (-0.76, 1.30), (-0.80, 1.465)],
    [0.0, 0.2, 0.09, 0.13, 0.2, 0.0], step=0.06,
)
WINDSHIELD = mm.outline([(-0.93, 1.555), (0.93, 1.555), (0.79, 1.84), (-0.79, 1.84)], [0.05, 0.05, 0.07, 0.07])
REAR_WINDOW = mm.outline([(-0.70, -2.22), (0.70, -2.22), (0.68, -1.28), (-0.68, -1.28)], [0.06, 0.06, 0.08, 0.08])
HOOD = mm.outline([(-1.16, 1.17), (1.16, 1.17), (1.09, 3.28), (-1.09, 3.28)], [0.07, 0.07, 0.10, 0.10])
SCOOP = mm.outline([(-0.33, 1.52), (0.33, 1.52), (0.30, 2.46), (-0.30, 2.46)], [0.08, 0.08, 0.12, 0.12], step=0.06)
TRUNK = mm.outline([(-1.02, -2.47), (1.02, -2.47), (1.10, -2.93), (-1.10, -2.93)], 0.07)
GAP, SOFT = 0.008, 0.013  # half a shut line, and the rounding of its edges


def _arch_cutter(arch, inner, sign):
    y, z, r = arch
    return tk.cylinder("Arch", r, 2.0 - inner, (sign * (inner + 2.0) / 2, y, z), "X", "BodyPaint", sides=72)


def _floor_cutter():
    """Opens the casting from below, inside the sills."""
    ys = np.linspace(-3.28, 3.26, 30)
    half = side(ys, sill(ys) + 0.03) - 0.15
    right = np.stack([half, ys], 1)
    ring = np.concatenate([right, (right * [-1, 1])[::-1]])
    return mm.tunnel("Floor", [np.column_stack([ring, np.full(len(ring), z)]) for z in (-0.5, 0.64)])


def _in_cabin(x, y, z):
    """Between the bulkheads, and above the shelf under the rear window."""
    return ((y > -1.42) & (y < 1.08) & (z > 0.56)) | ((y > -2.28) & (y <= -1.42) & (z > 1.40) & (np.abs(x) < 1.1))


def castings():
    """The painted shell with every opening, and the two doors cut out of it."""
    outer = skin(body, cabin, form, GRID)
    inner, inner_quads = skin(body, cabin, form, COARSE)
    shell = mm.hollow("Shell", outer, (inner - form.normal(inner) * SHEET, inner_quads), HEADLINER, _in_cabin)
    doors = []
    for sign, look in ((-1, "left"), (1, "right")):
        cutter = mm.panel_cutter(mm.Edge(form, DOOR, look), sign * 0.95, sign * 4.0, SOFT, GAP)
        doors.append(mm.boolean(mm.duplicate(shell, "Door"), cutter, "INTERSECT"))
    cuts = [_floor_cutter()]
    for sign, look in ((1, "right"), (-1, "left")):
        cuts += [_arch_cutter(a, 0.86, sign) for a in (ARCH_FRONT, ARCH_REAR)]
        cuts.append(mm.hole_cutter(mm.Edge(form, WINDOW, look), sign * 0.7, sign * 4.0))
        cuts.append(mm.hole_cutter(mm.Edge(form, DOOR, look), sign * 0.7, sign * 4.0, SOFT, GAP))
    cuts.append(mm.hole_cutter(mm.Edge(form, WINDSHIELD, "front"), -0.4, 6.0))
    cuts.append(mm.hole_cutter(mm.Edge(form, REAR_WINDOW, "top"), 1.2, 4.0))
    cuts.append(mm.hole_cutter(mm.Edge(form, GRILLE, "front"), 3.0, 6.0))
    cuts.append(mm.hole_cutter(mm.Edge(form, TAIL_PANEL, "rear"), -3.0, -6.0))
    cuts.append(mm.hole_cutter(mm.Edge(form, HOOD, "top"), 1.0, 4.0, SOFT, GAP))
    cuts.append(mm.groove_cutter(mm.Edge(form, TRUNK, "top"), 0.020, 0.04, 0.010))
    return mm.boolean(shell, cuts), doors[0], doors[1]


# ---------------------------------------------------------------------------------------------
# Trim and glass


def arch_lips(field):
    """A rolled edge around every wheel arch."""
    made = []
    lip = [(-0.030, -0.04), (0.012, -0.04), (0.052, -0.010), (0.046, 0.010), (0.024, 0.026), (-0.004, 0.030), (-0.024, 0.018), (-0.030, 0.0)]
    for look in ("right", "left"):
        for y, z, r in (ARCH_FRONT, ARCH_REAR):
            low = float(sill(y)) + 0.075
            a0 = math.asin((low - z) / r)
            a = np.linspace(a0, math.pi - a0, 44)
            line = np.column_stack([y + r * np.cos(a), z + r * np.sin(a)])
            edge = mm.Edge(field, line, look, closed=False)
            out = np.column_stack([np.zeros(len(a)), np.cos(a), np.sin(a)])
            flip = np.sign((edge.b * out).sum(1))[:, None]
            edge.b = edge.b * flip
            made.append(mm.sweep_edge("Lip", edge, lip, "BodyPaint"))
    return made


def window_trim(field):
    """Bright frames around all glass, slightly proud of the paint."""
    made = []
    bright = [(-0.008, -0.03), (0.030, -0.03), (0.030, 0.006), (0.022, 0.015), (0.008, 0.016), (-0.002, 0.010), (-0.008, 0.0)]
    # The side frame leaves out the edge on the door: that strip belongs to the door.
    ring = WINDOW
    first = next(i for i, p in enumerate(ring) if p[0] < 0.70 and p[1] > 1.47)
    last = max(i for i, p in enumerate(ring) if p[1] > 1.50)
    for look in ("right", "left"):
        edge = mm.Edge(field, ring, look)
        for name in ("p", "n", "b", "t"):
            setattr(edge, name, getattr(edge, name)[first : last + 1])
        edge.closed = False
        made.append(mm.sweep_edge("Trim", edge, bright, "Chrome"))
    made.append(mm.sweep_edge("Trim", mm.Edge(field, WINDSHIELD, "front"), bright, "Chrome"))
    made.append(mm.sweep_edge("Trim", mm.Edge(field, REAR_WINDOW, "top"), bright, "Chrome"))
    return made


DOOR_GLASS = mm.outline([(0.76, 1.42), (0.165, 1.80), (-0.755, 1.80), (-0.81, 1.42)], [0.0, 0.05, 0.03, 0.0])
QUARTER_GLASS = mm.outline([(-0.765, 1.80), (-0.80, 1.805), (-1.10, 1.76), (-1.46, 1.545), (-0.84, 1.50), (-0.825, 1.52)], [0.0, 0.3, 0.2, 0.05, 0.03, 0.0])


def glass(out):
    """All panes that stay with the body."""
    for look, s in (("right", 1), ("left", -1)):
        out.add(mp.pane(cabin, QUARTER_GLASS, look), "WindowTint")
        # The bright divider the door glass closes against.
        post = mm.on_body(cabin, np.column_stack([np.linspace(-0.80, -0.74, 7), np.linspace(1.44, 1.815, 7)]), look)
        post = post - cabin.normal(post) * 0.018
        out.add(sweep(post, [(-0.016, -0.02), (0.016, -0.02), (0.016, 0.014), (-0.016, 0.014)], up=(s, 0, 0)), "Chrome")
    out.add(mp.pane(cabin, WINDSHIELD, "front"), "WindowTint")
    out.add(mp.pane(cabin, REAR_WINDOW, "top", sink=0.05), "WindowTint")


def louvres(out):
    """Six black slats over the rear window, on three rails. They lie a little flatter than the glass."""
    slat = [(-0.085, 0.030), (0.084, 0.000), (0.094, 0.004), (0.088, 0.014), (-0.085, 0.043)]
    xs = np.linspace(-0.665, 0.665, 9)
    for k in range(6):
        y = -1.36 - 0.155 * k
        out.add(sweep([(x, y, float(cabin_top(abs(x), y))) for x in xs], slat), "BlackPlastic")
    ys = np.linspace(-1.27, -2.22, 7)
    for x in (-0.60, 0.0, 0.60):
        line = [(x, y, float(cabin_top(abs(x), y)) - 0.012) for y in ys]
        out.add(sweep(line, [(-0.018, -0.02), (0.018, -0.02), (0.018, 0.022), (-0.018, 0.022)]), "BlackPlastic")
    for x in (-0.60, 0.60):
        for y in (-1.285, -2.205):
            out.add(screw(0.018, 0.010).at(x, y, float(cabin_top(abs(x), y)) + 0.008), "Chrome", rank=2)


def cowl(out):
    """Black panel with slots between hood and windshield, two wipers."""
    for s in (-1, 1):
        pivot = np.array([s * 0.42 - 0.12, 1.085, 0.0])
        pivot[2] = float(top(abs(pivot[0]), pivot[1])) + 0.02
        out.add(can(0.028, 0.03, 0.008, 14).at(*pivot), "BlackPlastic", rank=1)
        tip2 = np.array([[pivot[0] + 0.50, 1.60]])
        tip = mm.on_body(cabin, tip2, "front")[0] + np.array([0, 0.012, 0.018])
        arm = tube([pivot + [0, 0, 0.025], pivot + (tip - pivot) * 0.5 + [0, 0.01, 0.028], tip], [0.013, 0.010, 0.008], 6)
        out.add(arm, "BlackPlastic", rank=1)
        ends = mm.on_body(cabin, np.array([[tip[0] - 0.26, 1.575], [tip[0], 1.60], [tip[0] + 0.24, 1.628]]), "front")
        out.add(tube(ends + np.array([0, 0.010, 0.014]), 0.010, 5), "BlackPlastic", rank=1)
    for k in range(-9, 10):
        x = k * 0.088
        y = 1.125
        out.add(block(0.055, 0.022, 0.012).at(x, y - 0.02, float(top(abs(x), y)) + 0.002), "BlackPlastic", rank=2)


# ---------------------------------------------------------------------------------------------
# Parts that come off


def hood_part(out):
    """The hood: a pressed sheet with the power bulge, a hole for the scoop, pins and stiffeners below."""
    offsets = (-0.10, -0.06, -0.03, 0.0, 0.03, 0.06, 0.10)
    ys, wide = np.linspace(1.22, 2.93, 24), np.linspace(-0.36, 0.36, 9)
    lines = [np.column_stack([s * (bulge_width(ys) + d), ys]) for d in offsets for s in (-1, 1)]
    lines += [np.column_stack([wide, np.full(9, BULGE_FRONT + 2.2 * d)]) for d in offsets]
    panel = mp.sheet(hood, HOOD, "top", thickness=0.05, bevel=SOFT, inset=GAP, spacing=0.12, lines=lines)
    obj = mm.mesh_object("Hood", panel.v, panel.f, ["BodyPaint"])
    obj = mm.boolean(obj, mm.hole_cutter(mm.Edge(hood, SCOOP, "top"), 1.1, 4.0))
    for s in (-1, 1):
        # Pins with clips and lanyards at the front corners.
        x, y = s * 0.80, 3.08
        p = mm.on_body(hood, np.array([[x, y]]), "top")[0]
        n = hood.normal(p[None])[0]
        out.add(on_surface(can(0.050, 0.012, 0.005, 20), p - n * 0.002, n), "Chrome", rank=1)
        out.add(on_surface(can(0.017, 0.055, 0.006, 12), p, n), "Chrome", rank=1)
        clip = tube([p + n * 0.036 + np.array(d) for d in ((-0.05, 0.0, 0), (0.05, 0.0, 0), (0.062, -0.014, 0), (0.05, -0.028, 0), (-0.02, -0.028, 0))], 0.006, 5)
        out.add(clip, "BrushedSteel", rank=2)
        # Call-out on the flank of the bulge.
        word = letters("640", 0.125, 0.014, bold=0.003, slant=0.2)
        at = np.array([[s * 0.545, 1.98]])
        q = mm.on_body(hood, at, "top")[0]
        nq = hood.normal(q[None])[0]
        out.add(on_surface(word, q, nq, up=(-s * 0.3, 0, 1)), "Chrome", rank=1)
        # Hinge arms.
        out.add(rbox(0.05, 0.26, 0.03, 0.01).at(s * 1.0, 1.33, float(top(1.0, 1.33)) - 0.085), "Gunmetal", rank=1)
    # Stiffening ribs underneath.
    for a, b in (((-0.95, 1.35), (-0.45, 3.1)), ((0.95, 1.35), (0.45, 3.1)), ((-0.95, 1.32), (0.95, 1.32)), ((-0.9, 3.12), (0.9, 3.12))):
        t = np.linspace(0, 1, 9)
        line = np.column_stack([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
        z = np.array([float(top(abs(x), y)) for x, y in line]) - 0.062
        out.add(sweep(np.column_stack([line, z]), [(-0.05, -0.022), (0.05, -0.022), (0.035, 0.022), (-0.035, 0.022)]), "BodyPaint", rank=1)
    return obj


def door_parts(out, s):
    """What a door carries. `s` is -1 for the left door, 1 for the right one."""
    look = "right" if s > 0 else "left"
    # Belt moulding along the top edge.
    ys = np.linspace(0.835, -0.785, 20)
    line = mm.on_body(form, np.column_stack([ys, np.full(20, 1.462)]), look)
    n = form.normal(line)
    out.add(sweep(line + n * 0.004, [(-0.014, -0.02), (0.014, -0.02), (0.016, 0.0), (0.010, 0.014), (-0.010, 0.014), (-0.016, 0.0)], up=(s, 0, 0)), "Chrome")
    # The frameless window, standing in a dark seal.
    out.add(mp.pane(cabin, DOOR_GLASS, look), "WindowTint")
    seal = [(s * (float(cabin.side(y, 1.42)) - 0.065), y, 1.43) for y in np.linspace(0.80, -0.79, 9)]
    out.add(tube(seal, 0.030, 7), "BlackPlastic")
    # Handle: a bright bar on two feet over a shallow cup.
    at = np.array([[-0.52, 1.205]])
    p = mm.on_body(form, at, look)[0]
    n = form.normal(p[None])[0]
    cup = plate(mm.outline([(-0.13, -0.035), (0.13, -0.035), (0.13, 0.035), (-0.13, 0.035)], 0.034, 1.0, 0.012), 0.008, 0.004)
    out.add(on_surface(cup, p - n * 0.003, n), "Chrome", rank=1)
    out.add(on_surface(rbox(0.23, 0.030, 0.022, 0.010).at(0, 0.004, 0.036), p, n), "Chrome")
    for dy in (-0.09, 0.09):
        out.add(on_surface(can(0.013, 0.035, 0.003, 8).at(dy, 0.004, 0), p, n), "Chrome", rank=2)
    k = mm.on_body(form, np.array([[-0.52, 1.13]]), look)[0]
    out.add(on_surface(can(0.020, 0.010, 0.004, 12), k, n), "Chrome", rank=2)
    # Mirror: bullet housing on a stalk.
    base = mm.on_body(form, np.array([[0.62, 1.418]]), look)[0]
    head = base + np.array([s * 0.055, -0.015, 0.13])
    out.add(tube([base - [0, 0, 0.02], base + [s * 0.02, 0, 0.05], head], [0.032, 0.020, 0.018], 10), "Chrome")
    shell = outward(_bullet(0.105, 0.17))
    out.add(shell.facing((0, 1, 0)).scaled(1.18, 1, 0.82).at(*head), "BodyPaint")
    out.add(can(0.094, 0.008, 0.003, 24).facing((0, -1, 0)).scaled(1.18, 1, 0.82).at(head[0], head[1] - 0.052, head[2]), "Chrome")
    # Inside: trim board with armrest, window crank and speaker.
    board = mm.outline([(0.78, 1.36), (0.76, 0.60), (-0.68, 0.60), (-0.66, 1.36)], 0.08, 0.3)
    x_in = lambda y, z: float(side(y, z)) - SHEET - 0.035
    flat = plate(board, 0.03, 0.01)
    v = flat.v.copy()
    pts = np.column_stack([s * (np.array([x_in(y, z) for y, z in v[:, :2]]) - v[:, 2]), v[:, 0], v[:, 1]])
    out.add(outward(Piece(pts, flat.f)), *SADDLE)
    xa = x_in(-0.1, 1.05) - 0.06
    out.add(rbox(0.11, 0.62, 0.075, 0.03, 2).at(s * xa, -0.12, 1.02), *SADDLE)
    out.add(can(0.03, 0.03, 0.008, 14).facing((-s, 0, 0)).at(s * (xa + 0.03), 0.34, 0.95), "Chrome", rank=1)
    out.add(rbox(0.015, 0.14, 0.025, 0.006).turned(x=35).at(s * (xa - 0.005), 0.38, 0.98), "Chrome", rank=1)
    out.add(can(0.10, 0.012, 0.004, 24).facing((-s, 0, 0)).at(s * (x_in(0.5, 0.78) - 0.03), 0.50, 0.78), "BlackPlastic", rank=1)
    # Hinges and latch on the cut edges.
    for z in (0.72, 1.18):
        out.add(rbox(0.05, 0.05, 0.10, 0.012).at(s * (float(side(0.85, z)) - 0.10), 0.80, z), "Gunmetal", rank=1)
    out.add(rbox(0.05, 0.03, 0.12, 0.01).at(s * (float(side(-0.76, 0.98)) - 0.10), -0.735, 0.98), "BrushedSteel", rank=1)


def _bullet(radius, length):
    profile = [(0, -0.05), (radius * 0.93, -0.05), (radius, -0.035)]
    for k in range(1, 9):
        a = math.pi / 2 * k / 8
        profile.append((radius * math.cos(a) ** 0.8, -0.035 + (length * 0.75) * math.sin(a)))
    profile[-1] = (0, -0.035 + length * 0.75)
    return lathe(profile, 28)


def _deck(x, y):
    """Height of the rear deck, following the rounded edge down at the sides."""
    r = 0.10
    d = np.clip((np.abs(x) - side(y, shoulder(y)) + r) / r, 0.0, 0.98)
    return top(x, y) - r * (1 - np.sqrt(1 - d**2))


def spoiler_top(x, y):
    """Upper side of the ducktail. It runs out into the hips on both sides."""
    up = np.clip((-2.97 - y) / 0.55, 0.0, 1.0)
    ends = np.clip(1.0 - (np.abs(x) / 1.365) ** 9, 0.0, 1.0)
    return _deck(x, y) + 0.006 + 0.165 * up**1.8 * ends


def spoiler(out):
    """The ducktail: a wedge that grows out of the rear deck."""
    xs = np.concatenate([[-1.36, -1.33, -1.28, -1.22], np.linspace(-1.12, 1.12, 21), [1.22, 1.28, 1.33, 1.36]])
    us = np.concatenate([np.linspace(0, 0.9, 9), [0.95, 0.98, 1.0]])
    n, m = len(xs), len(us)
    y_back = tail(np.abs(xs), 1.45) - 0.035
    grid = np.zeros((n, m, 3))
    for j, u in enumerate(us):
        y = -2.95 + (y_back + 2.95) * u
        grid[:, j] = np.column_stack([xs, y, spoiler_top(xs, y)])
    # The rear edge is rounded over a blunt back.
    lift = grid[:, -1, 2] - _deck(xs, y_back)
    grid[:, -1, 2] -= 0.016
    grid[:, -2, 2] -= 0.004
    back = [grid[:, -1] + np.column_stack([np.zeros(n), np.full(n, dy), -dz * np.maximum(lift, 0.03)]) for dy, dz in ((-0.006, 0.10), (0.0, 0.25), (0.02, 1.35))]
    lower = np.column_stack([xs, np.full(n, -2.95), _deck(xs, np.full(n, -2.95)) - 0.03])
    rows = [grid[:, j] for j in range(m)] + back + [lower]
    points = np.concatenate(rows)
    k = len(rows)
    faces = []
    for a in range(k):
        b = (a + 1) % k
        faces += [(a * n + i, a * n + i + 1, b * n + i + 1, b * n + i) for i in range(n - 1)]
    faces.append(tuple(a * n for a in range(k)))
    faces.append(tuple(a * n + n - 1 for a in reversed(range(k))))
    out.add(outward(Piece(points, faces)), "BodyPaint")
    # Rubber lip along the edge.
    edge = grid[np.abs(xs) < 1.25, -2] + np.array([0, 0.004, 0.010])
    out.add(sweep(edge, [(-0.016, -0.012), (0.016, -0.012), (0.016, 0.004), (0.006, 0.012), (-0.010, 0.012)]), "BlackPlastic")


def under_spoiler(out):
    """Mounting pads that show when the ducktail is gone."""
    for x in (-0.95, -0.32, 0.32, 0.95):
        y = -3.22
        z = float(top(abs(x), y))
        out.add(rbox(0.12, 0.09, 0.016, 0.005).at(x, y, z), "Gunmetal", rank=1)
        out.add(bolt(0.022, 0.018).at(x, y, z + 0.006), "BrushedSteel", rank=1)

