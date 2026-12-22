# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Nose and tail of Nightshift: projector lamps, bumper covers with everything screwed to them, and what is
behind the covers when they are gone."""

import math

import numpy as np

import muscle_mesh as mm
import muscle_parts as mp
from muscle_kit import (
    TAU, Group, Piece, block, bolt, can, donut, framed, lathe, letters, on_surface, outward, plate, rbox, screw,
    sweep, tube,
)
from nightshift_panels import INTAKE, LAMP, TAIL_PANEL
from nightshift_shape import body, nose, tail

CARBON = "BlackPlastic"
STRAP = ("ColorPlastic", "#d3202a")
PLATE = ("ColorPlastic", "#e9edf2")
AMBER = "SignalLens"
SPLITTER = 0.375  # height of the splitter's lower side
PLATE_Z = 0.665
EXHAUST = (0.80, -3.47, 0.40)


def badge(size):
    """A crescent moon in a hexagon, standing on z = 0, looking along +Z."""
    s = size
    out = Group()
    hexagon = [(0.5 * s * math.sin(TAU * k / 6), -0.5 * s * math.cos(TAU * k / 6)) for k in range(6)]
    out.add(plate(np.array(hexagon), 0.09 * s, 0.03 * s), "Chrome")
    out.add(plate(np.array(hexagon) * 0.80, 0.105 * s, 0.01 * s), CARBON, rank=1)
    a = np.radians(np.linspace(50, 310, 15))
    outer = np.column_stack([0.31 * s * np.cos(a), 0.31 * s * np.sin(a)])
    b = np.radians(np.linspace(300, 60, 11))
    inner = np.column_stack([0.12 * s + 0.245 * s * np.cos(b), 0.27 * s * np.sin(b)])
    out.add(plate(np.concatenate([outer, inner]), 0.05 * s, 0.015 * s).at(-0.02 * s, 0, 0.10 * s), "Chrome")
    return out


def _contour(z, end, out=0.0):
    """Points around nose (`end` > 0) or tail at height z, from the right arch to the left one, pushed out."""
    centre = math.copysign(2.35, end)
    turn = 0 if end > 0 else math.pi
    p = body.around((0, centre, z), turn + np.radians(np.linspace(90, -90, 200)))
    p = p[np.abs(p[:, 1]) > abs(end)]
    n = body.normal(p)
    n[:, 2] = 0
    n /= np.linalg.norm(n, axis=1)[:, None]
    return p + n * out


def _even(points, step):
    d = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
    t = np.linspace(0, d[-1], max(2, round(d[-1] / step)) + 1)
    return np.column_stack([np.interp(t, d, points[:, k]) for k in range(3)])


def _clip(a, b, ring):
    """The piece of the line a-b inside a convex outline, or None."""
    d, lo, hi = b - a, -1e9, 1e9
    for p, q in zip(ring, np.roll(ring, -1, axis=0)):
        n = np.array([-(q - p)[1], (q - p)[0]])
        side, slope = n @ (a - p), n @ d
        if abs(slope) < 1e-12:
            if side < 0:
                return None
        elif slope > 0:
            lo = max(lo, -side / slope)
        else:
            hi = min(hi, -side / slope)
    return (a + d * lo, a + d * hi) if lo < hi - 1e-3 else None


def _mesh(out, outline, depth, pitch=0.088, wire=0.009):
    """A diamond grid behind an opening in the nose."""
    ring = mm.grown(outline, 0.015)
    reach = 2.5
    for lean in (-1, 1):
        for k in range(-40, 41):
            a = np.array([k * pitch - reach * lean * 0.8, 0.6 - reach])
            b = np.array([k * pitch + reach * lean * 0.8, 0.6 + reach])
            piece = _clip(a, b, ring)
            if piece is None or np.linalg.norm(piece[1] - piece[0]) < 0.03:
                continue
            ts = np.linspace(0, 1, 3)
            line = [piece[0] + (piece[1] - piece[0]) * t for t in ts]
            points = [(x, float(nose(abs(x), z)) - depth - 0.004 * lean, z) for x, z in line]
            out.add(sweep(points, [(-wire / 2, -0.004), (wire / 2, -0.004), (wire / 2, 0.004), (-wire / 2, 0.004)], up=(0, 1, 0)), CARBON, rank=1)


def _projector(radius):
    """A projector lamp looking along +Z, its rim at z = 0: glass deep in a stepped chrome funnel, with a ring of
    light around it."""
    out = Group()
    r = radius
    funnel = [(1.0, -0.10), (1.0, -0.006), (0.95, 0.0), (0.90, -0.004), (0.82, -0.022), (0.79, -0.022), (0.72, -0.044), (0.60, -0.052)]
    out.add(lathe([(r * a, z) for a, z in funnel], 26, True), "Chrome")
    out.add(donut(r * 0.86, r * 0.055, 26, 5).at(0, 0, -0.010), "EnergyGlow", rank=1)
    out.add(lathe([(r * 0.68, -0.060), (r * 0.66, -0.036), (r * 0.42, -0.012), (0, -0.002)], 24, True), "HeadlightLens")
    return out


def _paint_y(x, z):
    """How far forward the paint is at a place seen from the front, also where the nose bends into the side."""
    return mm.on_body(body, np.column_stack([np.broadcast_to(x, np.shape(z)), z]), "front")[:, 1]


def lamps(out):
    """The two lamp units beside the hood edge."""
    for s in (-1, 1):
        ring = LAMP if s > 0 else (LAMP * [-1, 1])[::-1]
        out.add(mp.tray(ring, lambda x, z: _paint_y(x, z) - 0.05, 3.02, wall=0.02, grow=0.012, taper=0.02), CARBON)
        for x, z, r in ((0.795, 0.929, 0.054), (0.935, 0.939, 0.057)):
            y = float(nose(x, z)) - 0.055
            out.extend(mp.placed(_projector(r), (s * x, y, z), (s * 0.12, 1, 0)))
        # Amber corner, following the bend.
        xs = np.linspace(1.045, 1.180, 5)
        for slot, back, tall in (("Chrome", 0.080, 0.040), (AMBER, 0.056, 0.028)):
            line = [(s * x, float(nose(x, 0.945)) - back, 0.945) for x in xs]
            bar = [(-0.03, -tall), (0.008, -tall), (0.018, 0.0), (0.008, tall), (-0.03, tall)]
            out.add(sweep(line, bar[::s]), slot)
        for x in (0.725, 1.015):
            out.add(screw(0.010, 0.006).facing((0, 1, 0)).at(s * x, float(nose(x, 0.96)) - 0.058, 0.955), "BrushedSteel", rank=2)


def emblem(out):
    z = 0.905
    p = mm.on_body(body, np.array([[0.0, z]]), "front")[0]
    n = body.normal(p[None])[0]
    place = Group()
    place.items = [(on_surface(q, p - n * 0.004, n), sl, r) for q, sl, r in badge(0.17).items]
    out.extend(place)


def behind_front(out):
    """Intercooler with its pipes, crash beam and radiator: seen through the mesh and once the cover is off."""
    y = 3.10
    out.add(rbox(1.36, 0.10, 0.25, 0.012).at(0, y, 0.605), "BrushedSteel")
    for k in range(9):
        out.add(rbox(1.35, 0.125, 0.010, 0.0).at(0, y, 0.495 + 0.0275 * k), "BrushedSteel", rank=1)
    for k in range(17):
        out.add(block(0.010, 0.115, 0.24).at(-0.64 + 0.08 * k, y, 0.605), "BrushedSteel", rank=2)
    for s in (-1, 1):
        out.add(rbox(0.13, 0.15, 0.27, 0.04).at(s * 0.735, y, 0.605), "ZincAlloy")
        out.add(tube([(s * 0.76, y - 0.02, 0.66), (s * 0.79, y - 0.16, 0.76), (s * 0.70, y - 0.34, 0.84)], 0.048, 10), "BrushedSteel")
        out.add(can(0.058, 0.07, 0.006, 14).facing((-s * 0.1, -0.8, 0.5)).at(s * 0.785, y - 0.12, 0.735), "ColorPlastic", "#1d5fc2", rank=1)
        # Frame ends with bolts, holding the crash beam.
        out.add(rbox(0.12, 0.40, 0.13, 0.02).at(s * 0.60, 2.92, 0.80), "Gunmetal")
        for dz in (-0.03, 0.03):
            out.add(bolt(0.014, 0.014).facing((0, 1, 0)).at(s * 0.60, 3.185, 0.785 + dz), "BrushedSteel", rank=2)
    beam = [(x, 3.15 - 0.09 * x * x, 0.785) for x in np.linspace(-1.02, 1.02, 9)]
    out.add(sweep(beam, [(-0.03, -0.05), (0.03, -0.05), (0.035, 0.0), (0.03, 0.05), (-0.03, 0.05)]), "Gunmetal")
    out.add(rbox(1.30, 0.06, 0.42, 0.01).at(0, 2.80, 0.76), CARBON)
    # Maker's name on the core.
    word = letters("NIGHTSHIFT", 0.115, 0.012, bold=0.004, slant=0.2, spacing=1.05)
    out.add(word.facing((0, 1, 0)).at(0, y + 0.062, 0.605), CARBON, rank=1)


def _fin(points, normals, widths, up, thickness=0.012):
    """A thin winglet standing off the body: its root along `points`, its width given for every point."""
    p, n, w, up = np.asarray(points), np.asarray(normals), np.asarray(widths)[:, None], np.asarray(up, float)
    lower = [p - n * 0.02, p + n * w]
    rows = [lower[0], lower[1], lower[1] + up * thickness, lower[0] + up * thickness]
    m = len(p)
    faces = [(k * m + i, k * m + i + 1, (k + 1) % 4 * m + i + 1, (k + 1) % 4 * m + i) for k in range(4) for i in range(m - 1)]
    faces += [(0, m, 2 * m, 3 * m), (m - 1, 4 * m - 1, 3 * m - 1, 2 * m - 1)]
    return outward(Piece(np.concatenate(rows), faces))


def front_cover(out):
    """Everything screwed to the front bumper cover: mesh, splitter with stays, canards, tow strap."""
    _mesh(out, INTAKE, 0.075)
    rim = mm.grown(INTAKE, 0.004)
    points = np.array([(x, float(nose(abs(x), z)) - 0.012, z) for x, z in rim])
    out.add(sweep(points, [(-0.012, -0.05), (0.004, -0.05), (0.004, 0.010), (-0.012, 0.004)], up=(0, 1, 0), closed=True), CARBON)
    # Splitter: a flat board that follows the nose, with fences at both ends.
    edge = _even(_contour(0.455, 2.73, 0.095), 0.12)
    back = [(x, 2.73) for x in np.linspace(edge[-1, 0], edge[0, 0], 3)[1:-1]]
    board = np.concatenate([edge[:, :2], back])
    out.add(plate(board, 0.026, 0.006, under=True).at(0, 0, SPLITTER), CARBON)
    for s in (-1, 1):
        i = 0 if s > 0 else -1
        x, y = edge[i, 0], edge[i, 1]
        fence = mm.outline([(y, 0.0), (y + 0.34, 0.0), (y + 0.26, 0.07), (y, 0.13)], 0.02)
        side = plate(fence, 0.014, 0.004)
        out.add(outward(Piece(np.column_stack([s * (abs(x) - 0.006 - side.v[:, 2] - 0.16 * np.maximum(side.v[:, 0] - y - 0.1, 0)), side.v[:, 0], SPLITTER + 0.02 + side.v[:, 1]]), side.f)), CARBON, rank=1)
        # Stays.
        top = body.project(np.array([[s * 0.48, float(nose(0.48, 0.79)), 0.785]]))[0]
        foot = np.array([s * 0.51, top[1] + 0.055, SPLITTER + 0.025])
        out.add(tube([foot, top + [0, 0.012, 0]], 0.009, 6), "BrushedSteel", rank=1)
        out.add(can(0.018, 0.02, 0.005, 10).at(*foot), "BrushedSteel", rank=2)
        out.add(on_surface(can(0.018, 0.02, 0.005, 10), top, body.normal(top[None])[0]), "BrushedSteel", rank=2)
        # Two canards, rising towards the wheel.
        for z0, z1, wide in ((0.60, 0.665, 0.10), (0.715, 0.765, 0.085)):
            ring = _contour(z0, 2.78, 0.0)
            ring = ring[ring[:, 0] * s > 0.98]
            ring = _even(ring[np.argsort(-ring[:, 1])], 0.05)
            t = np.linspace(0, 1, len(ring))
            ring[:, 2] = z0 + (z1 - z0) * t**1.4
            on = body.project(ring)
            n = body.normal(on)
            n[:, 2] = 0
            out.add(_fin(on, n, wide * np.clip(t * 1.35, 0.03, 1.0) ** 0.8, (0, 0, 1)), CARBON, rank=1)
            for i in (len(on) // 3, 2 * len(on) // 3 + 1):
                out.add(on_surface(can(0.010, 0.006, 0.002, 8), on[i] + n[i] * 0.03 + [0, 0, 0.012], (0, 0, 1)), "BrushedSteel", rank=2)
    tow_strap(out, (0.60, float(nose(0.60, 0.44)) + 0.015, 0.435), 1)


def tow_strap(out, at, way):
    """A loop of red webbing. `way` 1 looks forward, -1 backward."""
    x, y, z = at
    loop = [(0, 0.03), (0.05, 0.022), (0.105, 0.0), (0.135, -0.045), (0.115, -0.085), (0.07, -0.075), (0.045, -0.035), (0.02, 0.0), (-0.02, 0.012)]
    path = mm.path([np.array([x, y + way * a, z + b]) for a, b in loop], 0.03, 1.0, 0.04)
    out.add(sweep(path, [(-0.030, -0.005), (0.030, -0.005), (0.030, 0.005), (-0.030, 0.005)], up=(0, 0.2, 1)), *STRAP)
    out.add(rbox(0.085, 0.022, 0.045, 0.006).at(x, y + way * 0.004, z + 0.024), "BrushedSteel", rank=1)


# ---------------------------------------------------------------------------------------------
# Tail


def _round_tail(radius):
    """A round tail lamp along +Z: bright ring, red lens with a ring in it, small lamp in the middle."""
    r = radius
    out = Group()
    out.add(lathe([(r, -0.05), (r, 0.012), (r * 0.95, 0.022), (r * 0.86, 0.022), (r * 0.82, 0.008)], 30, True), "Chrome")
    out.add(lathe([(r * 0.83, 0.0), (r * 0.78, 0.018), (r * 0.60, 0.026), (r * 0.56, 0.018)], 30, True), "TaillightLens")
    out.add(lathe([(r * 0.57, 0.014), (r * 0.54, 0.036), (r * 0.38, 0.036), (r * 0.35, 0.018)], 24, True), CARBON)
    out.add(lathe([(r * 0.36, 0.016), (r * 0.29, 0.034), (0, 0.042)], 22, True), "TaillightLens")
    return out


def rear(out):
    """The recessed panel with four round lamps and the name between them."""
    floor = -3.20
    out.add(mp.tray(TAIL_PANEL, lambda x, z: tail(x, z) + 0.045, floor, wall=0.03, grow=0.012, taper=0.02), CARBON)
    for s in (-1, 1):
        for x, z, r in ((0.635, 1.062, 0.118), (0.955, 1.062, 0.118)):
            y = floor - 0.055
            out.add(can(r * 1.02, 0.075, 0.004, 24).facing((0, -1, 0)).at(s * x, floor + 0.01, z), CARBON)
            out.extend(mp.placed(_round_tail(r), (s * x, y - 0.015, z), (0, -1, 0)))
    word = letters("NIGHTSHIFT", 0.115, 0.014, bold=0.004, slant=0.2, spacing=1.05)
    out.add(word.facing((0, -1, 0)).at(0, floor + 0.002, 1.035), "Chrome", rank=1)
    out.extend(mp.placed(badge(0.10), (0, floor + 0.002, 1.14), (0, -1, 0)))
    # High brake light on the edge of the deck.
    out.add(rbox(0.52, 0.03, 0.022, 0.006).at(0, float(tail(0.0, 1.27)) + 0.02, 1.262), "TaillightLens", rank=1)


def behind_rear(out):
    """Crash beam, muffler and brackets behind the rear cover."""
    beam = [(x, -3.10 + 0.05 * x * x, 0.72) for x in np.linspace(-1.05, 1.05, 7)]
    out.add(sweep(beam, [(-0.03, -0.055), (0.03, -0.055), (0.035, 0.0), (0.03, 0.055), (-0.03, 0.055)]), "Gunmetal")
    for s in (-1, 1):
        out.add(rbox(0.12, 0.34, 0.12, 0.02).at(s * 0.62, -2.92, 0.72), "Gunmetal")
        for dz in (-0.03, 0.03):
            out.add(bolt(0.014, 0.014).facing((0, -1, 0)).at(s * 0.62, -3.128, 0.72 + dz), "BrushedSteel", rank=2)


def rear_cover(out):
    """Number plate, diffuser, reflectors and tow strap on the rear bumper cover."""
    y = float(tail(0.0, PLATE_Z))
    rim = mm.outline([(-0.29, -0.095), (0.29, -0.095), (0.29, 0.095), (-0.29, 0.095)], 0.025, 1.0)
    out.add(plate(rim, 0.016, 0.004).facing((0, -1, 0)).at(0, y + 0.002, PLATE_Z), *PLATE)
    out.add(framed(rim, 0.016, 0.026, 0.005).facing((0, -1, 0)).at(0, y + 0.002, PLATE_Z), CARBON)
    out.add(letters("NS 064", 0.145, 0.016, bold=0.004).facing((0, -1, 0)).at(0, y - 0.010, PLATE_Z - 0.004), "ColorPlastic", "#10141c", rank=1)
    for s in (-1, 1):
        x, z = 0.92, 0.70
        p = body.project(np.array([[s * x, float(tail(x, z)), z]]))[0]
        n = body.normal(p[None])[0]
        rim = mm.outline([(-0.13, -0.028), (0.13, -0.028), (0.13, 0.028), (-0.13, 0.028)], 0.024, 1.0)
        out.add(on_surface(plate(rim, 0.012, 0.005), p - n * 0.004, n), "TaillightLens", rank=1)
    # Diffuser: a rising floor with five fins.
    y0, y1, z0, z1 = -2.80, -3.46, 0.405, 0.535
    ramp = np.array([(-0.62, y0), (0.62, y0), (0.72, y1), (-0.72, y1)])
    board = plate(mm.outline(ramp, 0.03, 1.0), 0.022, 0.0)
    lift = lambda yy: z0 + (z1 - z0) * np.clip((y0 - yy) / (y0 - y1), 0, 1) ** 1.3
    grid = np.column_stack([board.v[:, :2], board.v[:, 2] + lift(board.v[:, 1])])
    out.add(Piece(grid, board.f), CARBON)
    for x in (-0.62, -0.31, 0.0, 0.31, 0.62):
        fin = mm.outline([(y0 - 0.06, 0.40), (y1 - 0.045, 0.395), (y1 - 0.03, 0.55), (y0 - 0.06, 0.425)], 0.015, 1.0)
        piece = plate(fin, 0.018, 0.004, under=True)
        lean = x * 0.10
        out.add(outward(Piece(np.column_stack([x + lean * (y0 - piece.v[:, 0]) + piece.v[:, 2] - 0.009, piece.v[:, 0], piece.v[:, 1]]), piece.f)), CARBON)
    tow_strap(out, (-0.80, float(tail(0.80, 0.53)), 0.52), -1)


def exhaust_tip(out):
    """One big round tip on the right."""
    out.extend(mp.exhaust_tip(0.128, 0.30).moved(*EXHAUST))

