# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The sheet metal of Nightshift: one casting, cut into shell, doors and two bumper covers; bolted-on flares,
vented hood, skirts, wing, glass."""

import math

import numpy as np

import muscle_mesh as mm
import toylib as tk
from muscle_kit import Piece, outward
from muscle_surface import skin
from nightshift_shape import (
    ARCH_FRONT, ARCH_REAR, BARE, COARSE, GRID, SHEET, body, cabin, form, shoulder, side, sill,
)

# Openings, drawn from the side in (y, z), from the front and rear in (x, z), from the top in (x, y).
WINDOW = mm.outline(
    [(1.00, 1.43), (0.42, 1.675), (-0.45, 1.70), (-0.95, 1.655), (-1.47, 1.475), (-0.76, 1.475), (-0.72, 1.43)],
    [0.0, 0.06, 0.3, 0.3, 0.04, 0.03, 0.0],
)
DOOR = mm.outline(
    [(1.05, 1.44), (1.08, 1.25), (1.02, 0.47), (-0.72, 0.47), (-0.68, 1.25), (-0.72, 1.44)],
    [0.0, 0.2, 0.09, 0.13, 0.2, 0.0], step=0.06,
)
WINDSHIELD = mm.outline([(-0.94, 1.475), (0.94, 1.475), (0.77, 1.71), (-0.77, 1.71)], [0.06, 0.06, 0.09, 0.09])
REAR_WINDOW = mm.outline([(-0.80, -1.93), (0.80, -1.93), (0.72, -1.13), (-0.72, -1.13)], [0.08, 0.08, 0.10, 0.10])
HOOD = mm.outline([(-1.08, 1.53), (1.08, 1.53), (1.00, 3.00), (-1.00, 3.00)], [0.07, 0.07, 0.12, 0.12])
VENTS = [mm.outline([(s * 0.26, 2.08), (s * 0.70, 2.02), (s * 0.66, 2.50), (s * 0.26, 2.56)][::s], 0.05) for s in (-1, 1)]
TRUNK = mm.outline([(-1.02, -2.17), (1.02, -2.17), (1.00, -3.12), (-1.00, -3.12)], 0.08)
LAMP = mm.outline([(0.70, 0.872), (1.235, 0.90), (1.20, 1.005), (0.72, 0.985)], [0.03, 0.035, 0.05, 0.03])
TAIL_PANEL = mm.outline([(-1.17, 0.925), (1.17, 0.925), (1.17, 1.20), (-1.17, 1.20)], [0.07, 0.07, 0.10, 0.10])
INTAKE = mm.outline([(-0.86, 0.47), (0.86, 0.47), (0.78, 0.735), (-0.78, 0.735)], [0.05, 0.05, 0.06, 0.06])
DUCT = mm.outline([(0.95, 0.475), (1.20, 0.50), (1.165, 0.70), (0.90, 0.735)], [0.04, 0.04, 0.05, 0.04])

GAP, SOFT = 0.008, 0.013
BUMPER_FRONT, BUMPER_REAR = 0.815, 0.83  # height of the shut lines above the bumper covers


def _both(outline):
    """An outline of the right side and its mirror image, both counter-clockwise."""
    return outline, (outline * [-1, 1])[::-1]


def _box(x, y0, y1, z0, z1):
    ring = np.array([(-x, y0), (x, y0), (x, y1), (-x, y1)])
    return mm.tunnel("Box", [np.column_stack([ring, np.full(4, z)]) for z in (z0, z1)])


def _front_box():
    return _box(2.0, 2.40, 4.0, -1.0, BUMPER_FRONT)


def _rear_box():
    return _box(2.0, -4.0, -2.36, -1.0, BUMPER_REAR)


def _arch_cutter(arch, inner, sign):
    y, z, r = arch
    return tk.cylinder("Arch", r, 2.0 - inner, (sign * (inner + 2.0) / 2, y, z), "X", "BodyPaint", sides=72)


def _floor_cutter():
    ys = np.linspace(-3.20, 3.18, 30)
    half = side(ys, sill(ys) + 0.03) - 0.15
    right = np.stack([half, ys], 1)
    ring = np.concatenate([right, (right * [-1, 1])[::-1]])
    return mm.tunnel("Floor", [np.column_stack([ring, np.full(len(ring), z)]) for z in (-0.5, 0.60)])


def _shut_line(z, centre):
    """The groove between body and bumper cover, from arch to arch."""
    angles = np.radians(np.linspace(-88, 88, 90)) + (0 if centre > 0 else math.pi)
    return mm.groove_cutter(mm.Edge.along(form, body.around((0, centre, z), angles)), 0.018, 0.045, 0.012)


def _in_cabin(x, y, z):
    """Between the bulkheads, and above the luggage floor under the rear window."""
    return ((y > -1.32) & (y < 1.46) & (z > 0.50)) | ((y > -2.03) & (y <= -1.32) & (z > 1.12) & (np.abs(x) < 1.1))


def castings():
    """The painted pieces: shell, left and right door, front and rear bumper cover."""
    outer = skin(body, cabin, form, GRID)
    inner, inner_quads = skin(body, cabin, form, COARSE)
    shell = mm.hollow("Shell", outer, (inner - form.normal(inner) * SHEET, inner_quads), BARE, _in_cabin)
    doors = []
    for sign, look in ((-1, "left"), (1, "right")):
        cutter = mm.panel_cutter(mm.Edge(form, DOOR, look), sign * 0.95, sign * 4.0, SOFT, GAP)
        doors.append(mm.boolean(mm.duplicate(shell, "Door"), cutter, "INTERSECT"))
    cuts = [_floor_cutter(), _shut_line(BUMPER_FRONT, 2.35), _shut_line(BUMPER_REAR, -2.35)]
    cuts += [_arch_cutter(a, 0.86, s) for s in (-1, 1) for a in (ARCH_FRONT, ARCH_REAR)]
    shell = mm.boolean(shell, cuts)
    front = mm.boolean(mm.duplicate(shell, "FrontCover"), _front_box(), "INTERSECT")
    rear = mm.boolean(mm.duplicate(shell, "RearCover"), _rear_box(), "INTERSECT")
    notch = tk.cylinder("Notch", 0.165, 1.2, (0.80, -3.3, 0.405), "Y", "BodyPaint", sides=48)
    rear = mm.boolean(rear, notch)
    front = mm.boolean(front, [mm.hole_cutter(mm.Edge(form, o, "front"), 2.75, 6.0) for o in (INTAKE, *_both(DUCT))])

    cuts = [_front_box(), _rear_box()]
    for sign, look in ((1, "right"), (-1, "left")):
        cuts.append(mm.hole_cutter(mm.Edge(form, WINDOW, look), sign * 0.7, sign * 4.0))
        cuts.append(mm.hole_cutter(mm.Edge(form, DOOR, look), sign * 0.7, sign * 4.0, SOFT, GAP))
    cuts.append(mm.hole_cutter(mm.Edge(form, WINDSHIELD, "front"), -0.4, 6.0))
    cuts.append(mm.hole_cutter(mm.Edge(form, REAR_WINDOW, "top"), 1.2, 4.0))
    cuts += [mm.hole_cutter(mm.Edge(form, o, "front"), 2.75, 6.0) for o in _both(LAMP)]
    cuts.append(mm.hole_cutter(mm.Edge(form, TAIL_PANEL, "rear"), -3.0, -6.0))
    cuts.append(mm.hole_cutter(mm.Edge(form, HOOD, "top"), 0.95, 4.0, SOFT, GAP))
    cuts.append(mm.groove_cutter(mm.Edge(form, TRUNK, "top"), 0.018, 0.04, 0.010))
    return mm.boolean(shell, cuts), doors[0], doors[1], front, rear


# ---------------------------------------------------------------------------------------------
# Flares


def _flare(arch, reach, s):
    """A boxed overfender: a square lip out to the tyre, a slope back to the body and a flange with rivets.
    Returns the mesh object and the rivet places [(point, normal)]."""
    yc, zc, r = arch
    low = math.asin((0.425 - zc) / r)
    a = np.linspace(low, math.pi - low, 46)
    # (distance from the arch, offset from the body, or None for the outer plane)
    profile = [
        (0.0, -0.05), (0.0, None), (0.012, None), (0.062, None), (0.080, None), (0.122, 0.036), (0.134, 0.017),
        (0.182, 0.014), (0.186, -0.02), (0.09, -0.05),
    ]
    drop = [0, 0.012, 0.0, 0.0, 0.010, 0, 0, 0, 0, 0]
    rows = []
    for k, (d, lift) in enumerate(profile):
        y = yc + (r + d) * np.cos(a)
        z = zc + (r + d) * np.sin(a)
        roof = shoulder(y) - 0.050 + 0.05 * d
        z = roof - np.logaddexp(0.0, (roof - z) / 0.012) * 0.012
        x = np.full(len(a), reach - drop[k]) if lift is None else side(y, z) + lift
        rows.append(np.column_stack([s * x, y, z]))
    m, n = len(rows), len(a)
    faces = [(k * n + i, k * n + i + 1, (k + 1) % m * n + i + 1, (k + 1) % m * n + i) for k in range(m) for i in range(n - 1)]
    faces += [tuple(k * n for k in range(m)), tuple(k * n + n - 1 for k in reversed(range(m)))]
    piece = outward(Piece(np.concatenate(rows), faces))
    middle = (rows[6] + rows[7]) / 2
    places = [middle[i] for i in range(3, n - 2, 4)]
    return mm.mesh_object("Flare", piece.v, piece.f, ["BodyPaint"]), places


def flares():
    """Overfenders, already split where body and bumper covers meet: (body, front cover, rear cover), each a list
    of (object, side), and the rivets [(point, side)]."""
    on_shell, on_front, on_rear, rivets = [], [], [], []
    for s in (-1, 1):
        for arch, reach, box, cover in ((ARCH_FRONT, 1.485, _front_box, on_front), (ARCH_REAR, 1.51, _rear_box, on_rear)):
            obj, places = _flare(arch, reach, s)
            cover.append(mm.boolean(mm.duplicate(obj, "FlareEnd"), box(), "INTERSECT"))
            on_shell.append(mm.boolean(obj, box()))
            rivets += [(p, s) for p in places]
    return on_shell, on_front, on_rear, rivets
