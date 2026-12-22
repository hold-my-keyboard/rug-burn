# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""What is bolted onto the sheet metal of Nightshift: vented hood, door fittings, big wing, skirts, glass, rivets."""

import math

import numpy as np

import muscle_mesh as mm
import muscle_parts as mp
from muscle_kit import (
    Piece, bolt, can, on_surface, outward, plate, rbox, rivet, screw, sweep, tube,
)
from nightshift_face import badge
from nightshift_panels import GAP, HOOD, REAR_WINDOW, SOFT, VENTS, WINDOW, WINDSHIELD
from nightshift_shape import GREY, SHEET, body, cabin, form, side, sill, top

CARBON = "BlackPlastic"


# ---------------------------------------------------------------------------------------------
# Glass


DOOR_GLASS = mm.outline([(1.05, 1.39), (0.42, 1.675), (-0.45, 1.70), (-0.645, 1.688), (-0.71, 1.39)], [0.0, 0.06, 0.3, 0.0, 0.0])
QUARTER_GLASS = mm.outline([(-0.66, 1.687), (-0.95, 1.655), (-1.47, 1.475), (-0.78, 1.45), (-0.72, 1.46)], [0.0, 0.3, 0.04, 0.0, 0.0])


def rubber(field):
    """Black seals around the glass that stays with the body."""
    made = []
    seal = [(-0.008, -0.03), (0.020, -0.03), (0.020, 0.003), (0.012, 0.009), (0.0, 0.008), (-0.008, -0.002)]
    first = next(i for i, p in enumerate(WINDOW) if p[0] < 1.0 and p[1] > 1.445)
    last = max(i for i, p in enumerate(WINDOW) if p[1] > 1.468)
    for look in ("right", "left"):
        edge = mm.Edge(field, WINDOW, look)
        for name in ("p", "n", "b", "t"):
            setattr(edge, name, getattr(edge, name)[first : last + 1])
        edge.closed = False
        made.append(mm.sweep_edge("Trim", edge, seal, CARBON))
    made.append(mm.sweep_edge("Trim", mm.Edge(field, WINDSHIELD, "front"), seal, CARBON))
    made.append(mm.sweep_edge("Trim", mm.Edge(field, REAR_WINDOW, "top"), seal, CARBON))
    return made


def glass(out):
    for look, s in (("right", 1), ("left", -1)):
        out.add(mp.pane(cabin, QUARTER_GLASS, look, sink=0.025), "WindowTint")
        post = mm.on_body(cabin, np.column_stack([np.linspace(-0.735, -0.655, 6), np.linspace(1.44, 1.70, 6)]), look)
        post = post - cabin.normal(post) * 0.016
        out.add(sweep(post, [(-0.026, -0.02), (0.026, -0.02), (0.026, 0.008), (-0.026, 0.008)], up=(s, 0, 0)), CARBON)
    out.add(mp.pane(cabin, WINDSHIELD, "front", sink=0.025), "WindowTint")
    out.add(mp.pane(cabin, REAR_WINDOW, "top", sink=0.025), "WindowTint")
    # One long wiper, parked.
    pivot = mm.on_body(form, np.array([[0.30, 1.545]]), "top")[0]
    out.add(can(0.024, 0.03, 0.006, 12).at(*(pivot + [0, 0, -0.004])), CARBON, rank=1)
    ends = mm.on_body(form, np.array([[-0.62, 1.50], [-0.30, 1.515], [0.05, 1.525]]), "front") + np.array([0, 0.016, 0.018])
    out.add(tube(ends, 0.009, 5), CARBON, rank=1)
    out.add(tube([pivot + [0, 0, 0.022], (pivot + ends[1]) / 2 + [0, 0.012, 0.028], ends[1] + [0, 0.004, 0.010]], [0.012, 0.009, 0.007], 6), CARBON, rank=1)


# ---------------------------------------------------------------------------------------------
# Hood


def hood_part(out):
    """The hood with two louvred vents, aero catches and ribs below."""
    ys = np.linspace(1.62, 2.92, 12)
    lines = [np.column_stack([np.full(12, x), ys]) for x in (-0.62, -0.3, 0.0, 0.3, 0.62)]
    panel = mp.sheet(body, HOOD, "top", thickness=0.045, bevel=SOFT, inset=GAP, spacing=0.12, lines=lines)
    obj = mm.mesh_object("Hood", panel.v, panel.f, ["BodyPaint"])
    obj = mm.boolean(obj, [mm.hole_cutter(mm.Edge(body, v, "top"), 0.8, 4.0, 0.012) for v in VENTS])
    for s in (-1, 1):
        # Louvres pressed out of the sheet: flush at the front, open towards the windshield.
        for k in range(4):
            y = 2.120 + 0.116 * k
            xs = np.linspace(0.266, 0.694 - (y - 2.02) / 12, 5)
            line = [(s * x, y - 0.135 * (x - 0.26), float(top(x, y))) for x in xs]
            slat = [(-0.052, -0.014), (0.036, 0.016), (0.040, 0.028), (0.030, 0.030), (-0.052, -0.002)]
            out.add(sweep(line, slat if s > 0 else [(-a, b) for a, b in slat]), "BodyPaint")
        # Dark net below the slats.
        ring = mm.grown(VENTS[0 if s < 0 else 1], 0.02)
        z = np.array([float(top(abs(x), y)) for x, y in ring]).mean() - 0.052
        out.add(plate(ring, 0.006, 0.0).at(0, 0, z), "InteriorDark")
        # Aero catch: an oval plate with a lever.
        p = mm.on_body(body, np.array([[s * 0.80, 2.80]]), "top")[0]
        n = body.normal(p[None])[0]
        oval = mm.outline([(-0.036, -0.085), (0.036, -0.085), (0.036, 0.085), (-0.036, 0.085)], 0.034, 1.0)
        up = (0, 1, 0)
        out.add(on_surface(plate(oval, 0.008, 0.003), p - n * 0.002, n, up), CARBON, rank=1)
        out.add(on_surface(rbox(0.036, 0.095, 0.010, 0.003).at(0, 0.012, 0.010), p, n, up), "BrushedSteel", rank=1)
        out.add(on_surface(can(0.013, 0.012, 0.003, 10).at(0, -0.055, 0.004), p, n, up), "BrushedSteel", rank=2)
    for a, b in (((-0.9, 1.72), (-0.16, 2.85)), ((0.9, 1.72), (0.16, 2.85)), ((-0.95, 1.66), (0.95, 1.66)), ((-0.88, 2.87), (0.88, 2.87))):
        t = np.linspace(0, 1, 7)
        line = np.column_stack([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
        z = np.array([float(top(abs(x), y)) for x, y in line]) - 0.056
        out.add(sweep(np.column_stack([line, z]), [(-0.045, -0.018), (0.045, -0.018), (0.032, 0.018), (-0.032, 0.018)]), "BodyPaint", rank=1)
    return obj


# ---------------------------------------------------------------------------------------------
# Doors


def _behind_skin(points, look):
    """How far from the middle of the car the inside of the sheet is, for points (y, z) on a side."""
    return np.abs(mm.on_body(form, points, look)[:, 0]) - SHEET - 0.032


def door_parts(out, s):
    look = "right" if s > 0 else "left"
    ys = np.linspace(1.02, -0.71, 14)
    line = mm.on_body(form, np.column_stack([ys, np.full(14, 1.436)]), look)
    n = form.normal(line)
    out.add(sweep(line + n * 0.002, [(-0.012, -0.02), (0.012, -0.02), (0.012, 0.004), (0.004, 0.010), (-0.012, 0.008)], up=(s, 0, 0)), CARBON)
    out.add(mp.pane(cabin, DOOR_GLASS, look, sink=0.025), "WindowTint")
    # Flush handle in a dark recess, and the lock.
    p = mm.on_body(form, np.array([[-0.50, 1.17]]), look)[0]
    n = form.normal(p[None])[0]
    cup = mm.outline([(-0.12, -0.030), (0.12, -0.030), (0.12, 0.030), (-0.12, 0.030)], 0.020, 1.0)
    out.add(on_surface(plate(cup, 0.007, 0.003), p - n * 0.003, n), CARBON, rank=1)
    out.add(on_surface(rbox(0.19, 0.034, 0.012, 0.005).at(-0.008 * s, 0.006, 0.010), p, n), "BodyPaint")
    k = mm.on_body(form, np.array([[-0.50, 1.105]]), look)[0]
    out.add(on_surface(can(0.016, 0.008, 0.003, 10), k, n), "BrushedSteel", rank=2)
    # Racing mirror: a teardrop on two thin stays.
    base = mm.on_body(form, np.array([[0.80, 1.405]]), look)[0]
    head = base + np.array([s * 0.12, -0.03, 0.115])
    for dy in (0.035, -0.045):
        out.add(tube([base + [0, dy, -0.015], head + [-s * 0.02, dy * 0.6, -0.03]], 0.011, 7), CARBON)
    shell = _teardrop(0.135, 0.062, 0.165)
    out.add(shell.scaled(s, 1, 1).turned(z=-s * 6).at(*head), "BodyPaint")
    out.add(plate(mm.outline([(-0.118, -0.048), (0.118, -0.048), (0.118, 0.048), (-0.118, 0.048)], 0.03, 1.0), 0.006, 0.002).facing((0, -1, 0)).turned(z=-s * 6).at(head[0], head[1] - 0.052, head[2]), "Chrome")
    # Inside: board with armrest, pull strap and window switch.
    board = mm.outline([(0.95, 1.37), (0.92, 0.55), (-0.60, 0.55), (-0.57, 1.37)], 0.08, 0.3)
    flat = plate(board, 0.03, 0.01)
    x = _behind_skin(flat.v[:, :2], look) - flat.v[:, 2]
    out.add(outward(Piece(np.column_stack([s * x, flat.v[:, 0], flat.v[:, 1]]), flat.f)), *GREY)
    xa, high = _behind_skin([(-0.10, 1.00), (0.02, 1.24)], look)
    out.add(rbox(0.11, 0.66, 0.06, 0.02).at(s * (xa - 0.06), -0.05, 0.98), "InteriorDark")
    out.add(mp.cushion(0.055, 0.66, 0.22, 0.02, 0.0).at(s * (high - 0.032), 0.02, 1.13), "ColorPlastic", "#8e1420")
    strap = [(s * (xa - 0.045), 0.42, 1.03), (s * (xa - 0.085), 0.30, 1.01), (s * (xa - 0.045), 0.18, 1.03)]
    out.add(sweep(strap, [(-0.018, -0.004), (0.018, -0.004), (0.018, 0.004), (-0.018, 0.004)], up=(s, 0, 0)), "ColorPlastic", "#d3202a", rank=1)
    for z in (0.66, 1.16):
        out.add(rbox(0.05, 0.05, 0.10, 0.012).at(s * (float(side(1.02, z)) - 0.10), 0.965, z), "Gunmetal", rank=1)
    out.add(rbox(0.05, 0.03, 0.12, 0.01).at(s * (float(side(-0.68, 0.95)) - 0.10), -0.655, 0.95), "BrushedSteel", rank=1)


def _teardrop(w, h, length):
    """A mirror housing: flat glass side at y = -0.05, pointed forwards."""
    a = np.radians(np.arange(0, 360, 20))
    rows = []
    for t in (0.0, 0.12, 0.35, 0.6, 0.82, 0.95):
        k = math.sqrt(max(0.0, 1 - t**2.2))
        c, d = np.cos(a), np.sin(a)
        rows.append(np.column_stack([
            np.sign(c) * np.abs(c) ** 0.65 * w * k, np.full(len(a), -0.05 + length * t), np.sign(d) * np.abs(d) ** 0.65 * h * k,
        ]))
    n = len(a)
    faces = [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for k in range(len(rows) - 1) for i in range(n)]
    faces += [tuple(range(n)), tuple((len(rows) - 1) * n + i for i in range(n))[::-1]]
    return outward(Piece(np.concatenate(rows), faces))


# ---------------------------------------------------------------------------------------------
# Wing

WING_Y, WING_Z = -3.16, 1.80  # leading third of the blade
STRUT_X = 0.56


def _airfoil(chord, camber=0.055, thick=0.085, count=9):
    """An upside-down wing section around the origin, (forward, up), trailing edge at the back and higher."""
    t = 0.5 * (1 - np.cos(np.linspace(0, math.pi, count)))
    body_ = 5 * thick * (0.2969 * np.sqrt(t) - 0.1260 * t - 0.3516 * t**2 + 0.2843 * t**3 - 0.1015 * t**4) * chord
    line = -camber * 4 * t * (1 - t) * chord
    x = (0.35 - t) * chord
    upper = np.column_stack([x, line + body_])
    lower = np.column_stack([x, line - body_])
    return np.concatenate([upper, lower[1:-1][::-1]])


def wing(out):
    """A big blade on two swan necks, with end plates, adjusting holes and a gurney flap."""
    chord = 0.56
    tilt = math.radians(-9)
    section = _airfoil(chord)
    c, s_ = math.cos(tilt), math.sin(tilt)
    section = np.column_stack([section[:, 0] * c - section[:, 1] * s_, section[:, 0] * s_ + section[:, 1] * c])
    xs = np.array([-1.36, -1.0, -0.6, -0.2, 0.2, 0.6, 1.0, 1.36])
    n = len(section)
    # The outer thirds sweep back a little, which keeps the blade from looking like a plank.
    rows = [np.column_stack([np.full(n, x), WING_Y + section[:, 0] - 0.05 * (abs(x) / 1.36) ** 3, WING_Z + section[:, 1] - 0.018 * (abs(x) / 1.36) ** 3]) for x in xs]
    faces = [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for k in range(len(xs) - 1) for i in range(n)]
    faces += [tuple(range(n)), tuple((len(xs) - 1) * n + i for i in range(n))[::-1]]
    out.add(outward(Piece(np.concatenate(rows), faces)), CARBON)
    back = np.array([[x, r[:, 1].min() + 0.004, r[np.argmin(r[:, 1]), 2] + 0.012] for x, r in zip(xs, rows)])
    out.add(sweep(back, [(-0.006, -0.016), (0.006, -0.016), (0.006, 0.022), (-0.006, 0.022)]), "TrimPaint", rank=1)
    for s in (-1, 1):
        # End plates.
        ring = mm.outline([(WING_Y + 0.26, WING_Z - 0.17), (WING_Y + 0.28, WING_Z + 0.05), (WING_Y - 0.42, WING_Z + 0.145), (WING_Y - 0.46, WING_Z - 0.07), (WING_Y - 0.24, WING_Z - 0.17)], [0.05, 0.05, 0.04, 0.05, 0.05], 1.0)
        piece = plate(ring, 0.022, 0.006, under=True)
        out.add(outward(Piece(np.column_stack([s * (1.355 + piece.v[:, 2]), piece.v[:, 0], piece.v[:, 1]]), piece.f)), "TrimPaint")
        for y, z in ((WING_Y + 0.12, WING_Z + 0.0), (WING_Y - 0.20, WING_Z + 0.02)):
            out.add(screw(0.014, 0.008).facing((s, 0, 0)).at(s * 1.377, y - 0.05, z), "BrushedSteel", rank=2)
        # Swan necks: from the deck forwards and up, then down onto the blade.
        zd = float(top(STRUT_X, -2.95)) + 0.022
        neck = mm.outline([
            (-3.12, zd), (-2.80, zd), (-2.80, zd + 0.05), (-2.915, zd + 0.22), (-2.90, WING_Z + 0.045), (-3.05, WING_Z + 0.115), (-3.28, WING_Z + 0.105),
            (-3.30, WING_Z + 0.02), (-3.10, WING_Z + 0.02), (-3.035, WING_Z - 0.03), (-3.055, zd + 0.20), (-3.12, zd + 0.05),
        ], [0.0, 0.0, 0.02, 0.10, 0.08, 0.06, 0.03, 0.02, 0.03, 0.05, 0.10, 0.02], 1.0)
        piece = plate(neck, 0.030, 0.007, under=True)
        out.add(outward(Piece(np.column_stack([s * STRUT_X + piece.v[:, 2] - 0.015, piece.v[:, 0], piece.v[:, 1]]), piece.f)), "BrushedSteel")
        for k in range(4):
            for face in (-1, 1):
                out.add(can(0.012, 0.004, 0.001, 9).facing((face, 0, 0)).at(s * STRUT_X + face * 0.0135, -3.10 - 0.045 * k, WING_Z + 0.072), CARBON, rank=2)
        for y in (-2.86, -3.06):
            for face in (-1, 1):
                out.add(bolt(0.016, 0.014).facing((face, 0, 0)).at(s * STRUT_X + face * 0.015, y, zd + 0.035), "Gunmetal", rank=2)
        out.add(rbox(0.12, 0.40, 0.024, 0.008).at(s * STRUT_X, -2.96, zd + 0.004), "BrushedSteel")
    out.extend(mp.placed(badge(0.13), (0, WING_Y - 0.04, WING_Z + 0.006), (0, 0.16, 1), (0, 1, 0)))


def under_wing(out):
    """Pads and studs on the deck that show when the wing is gone."""
    for s in (-1, 1):
        zd = float(top(STRUT_X, -2.95))
        out.add(rbox(0.15, 0.44, 0.022, 0.008).at(s * STRUT_X, -2.96, zd + 0.006), CARBON)
        for y in (-2.82, -3.10):
            out.add(bolt(0.020, 0.018).at(s * STRUT_X, y, zd + 0.014), "BrushedSteel", rank=1)


# ---------------------------------------------------------------------------------------------
# Skirts and rivets


def skirts(out):
    """Boards between the wheels with a raised rear end, screwed on, held by thin stays."""
    ys = np.linspace(1.30, -1.23, 9)
    for s in (-1, 1):
        inner = np.array([float(side(y, sill(y) + 0.05)) - 0.10 for y in ys])
        outer = np.array([1.40 + 0.085 * (i / 8) ** 0.8 for i in range(9)])
        ring = np.concatenate([np.column_stack([inner, ys]), np.column_stack([outer, ys])[::-1]])
        board = plate(ring, 0.026, 0.006, under=True).at(0, 0, 0.372)
        out.add(outward(Piece(board.v * [s, 1, 1], board.f)), CARBON)
        fence = mm.outline([(-1.23, 0.0), (-0.72, 0.0), (-0.86, 0.075), (-1.23, 0.15)], 0.02, 1.0)
        piece = plate(fence, 0.014, 0.003, under=True)
        x = np.interp(-piece.v[:, 0], -ys, outer) - 0.02 - piece.v[:, 2]
        out.add(outward(Piece(np.column_stack([s * x, piece.v[:, 0], 0.390 + piece.v[:, 1]]), piece.f)), CARBON, rank=1)
        for y in (0.95, 0.0, -0.62):
            foot = np.array([s * (float(np.interp(-y, -ys, outer)) - 0.03), y, 0.397])
            head = np.array([s * (float(side(y, 0.55)) - 0.004), y, 0.55])
            out.add(tube([foot, head], 0.0075, 6), "BrushedSteel", rank=1)
            out.add(can(0.015, 0.014, 0.004, 8).at(*foot), "BrushedSteel", rank=2)


def rivets(out, places):
    """Round heads along the flange of every flare. `places` is [(point, side)]."""
    for p, s in places:
        on = np.array([p])
        y, z = float(p[1]), float(p[2])
        n = body.normal(np.array([[s * float(side(y, z)), y, z]]))[0]
        out.add(on_surface(rivet(0.019, 0.011, 8), on[0] + n * 0.001, n), "BrushedSteel", rank=1)

