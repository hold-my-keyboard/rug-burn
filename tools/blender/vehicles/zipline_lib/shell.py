# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The thin polycarbonate body of the Zipline: cab, nose and side pods, cut from two smooth skins."""

import numpy as np

import buggy_kit as bk
from buggy_kit import curves as C
from buggy_kit import hardware as H
from buggy_kit import panels as P

from . import dims as D

WALL = 0.036
SEAM_Y = 0.90  # gap between nose and cab
REAR_EDGE = -1.17  # the cab ends here and lets the works show


def _row(y, top, roof, belt, half, low, crown=0.0, tuck=0.03):
    """Half a cross-section: over the roof (half width `roof`), down the glass to the belt, down the flank."""
    side = half - 0.03
    return [
        (0.0, y, top + crown), (roof * 0.55, y, top + crown * 0.6), (roof * 0.95, y, top - 0.012), (roof * 1.10, y, top - min(0.075, (top - belt) * 0.45)),
        (roof * 1.12 + (side - roof * 1.12) * 0.5, y, belt + (top - belt) * 0.42), (side - 0.035, y, belt + min(0.05, (top - belt) * 0.3)), (side + 0.01, y, belt + 0.004),
        (half, y, belt - 0.05), (half + 0.012, y, belt - (belt - low) * 0.5), (half - tuck * 0.4, y, low + 0.06), (half - tuck, y, low),
    ]


SKIN = P.Skin([
    _row(2.325, 0.905, 0.20, 0.875, 0.33, 0.80, tuck=0.06),
    _row(2.300, 0.965, 0.27, 0.915, 0.455, 0.765, tuck=0.05),
    _row(2.215, 1.045, 0.32, 0.965, 0.545, 0.745),
    _row(2.020, 1.105, 0.345, 1.010, 0.585, 0.735),
    _row(1.740, 1.160, 0.35, 1.055, 0.595, 0.735, 0.008),
    _row(1.440, 1.215, 0.36, 1.095, 0.60, 0.735, 0.012),
    _row(1.160, 1.275, 0.39, 1.125, 0.605, 0.735, 0.012),
    _row(0.930, 1.345, 0.43, 1.145, 0.615, 0.735, 0.008),
    _row(0.740, 1.470, 0.455, 1.155, 0.625, 0.735),
    _row(0.540, 1.625, 0.46, 1.160, 0.633, 0.735),
    _row(0.340, 1.745, 0.455, 1.163, 0.640, 0.735),
    _row(0.130, 1.795, 0.45, 1.165, 0.645, 0.735),
    _row(-0.180, 1.803, 0.45, 1.165, 0.645, 0.735),
    _row(-0.480, 1.800, 0.445, 1.160, 0.640, 0.735),
    _row(-0.720, 1.755, 0.43, 1.155, 0.630, 0.735),
    _row(-0.930, 1.650, 0.40, 1.145, 0.615, 0.735),
    _row(-1.100, 1.530, 0.37, 1.135, 0.595, 0.745),
    _row(-1.220, 1.450, 0.35, 1.125, 0.580, 0.76),
], mirror=True, inside=(0, 0, 1.0))

SCREEN = C.shape([(-0.505, 0.845), (0.505, 0.845), (0.40, 0.335), (-0.40, 0.335)], 0.075)  # x, y
FRONT_GLASS = C.shape([(0.715, 1.225), (0.280, 1.670), (0.040, 1.690), (0.040, 1.225)], 0.065)  # y, z
REAR_GLASS = C.shape([(-0.130, 1.225), (-0.130, 1.690), (-0.44, 1.685), (-0.83, 1.545), (-0.66, 1.225)], 0.07)
DOOR = P.groove(SKIN, [(-0.045, 0.90), (-0.045, 1.30), (-0.045, 1.67), (-0.026, 1.722), (0.020, 1.738), (0.14, 1.737), (0.255, 1.727)], 0.012)
POSTS = ((0.24, 1.17), (0.27, -1.055))  # where the body posts come through


def louvres():
    """Slots across the falling rear of the cab, seen from above."""
    return [C.shape(C.rect(0.52, 0.056, 0.026, (0, y)), 0.0) for y in (-0.730, -0.830, -0.930)]


def _post_holes():
    return [P.without(P.from_top(C.disc(s * x, y, 0.034))) for x, y in POSTS for s in (-1, 1)] if bk.detail().bolts else []


def cab(m):
    """The part of the shell that stays: roof, pillars, flanks behind the pods, with glass set in from behind."""
    d = bk.detail()
    glass = [P.from_side(FRONT_GLASS), P.from_side(REAR_GLASS)]
    side_only = lambda f: lambda p: np.maximum(f(p), 0.40 - np.abs(p[:, 0]))
    top_only = lambda f: lambda p: np.maximum(f(p), 1.24 - p[:, 2])
    cuts = [P.without(top_only(P.from_top(SCREEN))), *[P.without(side_only(g)) for g in glass]]
    cuts.append(P.without(top_only(P.from_top(C.disc(D.RING[0], D.RING[1], D.RING_R + 0.03)))))
    if d.level < 2:
        cuts += [P.without(top_only(P.from_top(f))) for f in louvres()]
        cuts.append(P.without(DOOR))
    cuts += _post_holes()
    sill = P.half(2, 0.80)
    borders = P.panel(m, SKIN, WALL, keep=P.inside(P.half(1, SEAM_Y - 0.007, above=False), P.half(1, REAR_EDGE), sill, *cuts), inner="InteriorDark", edge=0.013)
    if d.level < 2:
        window_rubber(m, borders)
    # Glass: a little larger than its window and set back behind the paint.
    grow = 0.022
    P.panel(m, SKIN, 0.03, "WindowTint", keep=top_only(P.grown(P.from_top(SCREEN), grow)), lift=-0.016, edge=0)
    for g in glass:
        for s in (-1, 1):
            P.panel(m, SKIN, 0.03, "WindowTint", keep=P.inside(P.grown(g, grow), lambda p, s=s: 0.40 - p[:, 0] * s), lift=-0.016, edge=0)
    if d.level < 2:
        # Dark glass under the louvres, so that the camera behind the car looks into the cabin.
        P.panel(m, SKIN, 0.03, "WindowTint", keep=top_only(P.from_top(C.shape(C.rect(0.62, 0.32, 0.05, (0, -0.830))))), lift=-0.05, edge=0)
        wiper(m)
        for s in (-1, 1):
            body_clip(m, *SKIN.above(s * POSTS[1][0], POSTS[1][1]), s)
            # A slim pull beside the shut line opens the door.
            at, out = SKIN.beside(0.004, 1.41, s)
            m.box((0.030, 0.135, 0.032), slot="Chrome", round=0.009 if d.level == 0 else 0, m=bk.axis_matrix(at + out * 0.002, out, up=(0, 0, 1)))
    if d.level < 3:
        mark = m.mark()
        mirror(m)
        m.mirror(mark)
    fins(m)
    rear_grille(m)


def window_rubber(m, borders):
    """A black bead in every window, between the paint and the glass."""
    for points, normals, outward, closed in borders:
        x, y, z = points.mean(0)
        window = z > 1.3 and (abs(x) > 0.42 or 0.45 < y < 0.75) and np.ptp(points, axis=0).max() > 0.4 and np.ptp(points[:, 1]) < 0.8
        # The door's shut line has two long sides close to each other and gets none.
        if window and closed and not (abs(x) > 0.42 and -0.06 < y < 0.14 and np.ptp(points[:, 2]) > 0.55):
            m.pipe(points + outward * 0.0165 - normals * 0.011, 0.0155, "BlackPlastic", sides=6 if bk.detail().level == 0 else 4, closed=True)


def mirror(m):
    """A small racing mirror on a stalk at the foot of the right screen pillar."""
    d = bk.detail()
    foot, out = SKIN.beside(0.775, 1.185)
    middle = foot + (0.185, -0.045, 0.150)
    m.tube([foot - out * 0.015, foot + (0.10, -0.015, 0.045), middle - (0.02, -0.01, 0.035)], 0.017, "BlackPlastic", bend=0.05, sides=6 if d.level == 0 else 4, ends=(None, None))
    around = C.TAU * np.arange((28, 12, 6)[d.level]) / (28, 12, 6)[d.level]
    # A soft rectangle, taller on the outer side.
    c, s = np.cos(around), np.sin(around)
    face = np.stack([np.sign(c) * np.abs(c) ** 0.72 * 0.108, np.sign(s) * np.abs(s) ** 0.72 * (0.056 + 0.010 * c)], axis=1)
    turn = bk.place(middle, rz=-9)

    def ring(scale, y):
        return bk.apply(turn, np.stack([face[:, 0] * scale, np.full(len(face), y), face[:, 1] * scale], axis=1))

    shape = [(0.34, 0.078), (0.70, 0.060), (0.93, 0.022), (1.0, -0.026), (0.985, -0.036), (0.90, -0.036), (0.88, -0.022)]
    if d.level > 1:
        shape = [(0.45, 0.075), (1.0, 0.0), (1.0, -0.036)]
    m.loft([ring(*step) for step in shape], "TrimPaint", angle=50)
    if d.level < 2:
        m.loft([ring(0.885, -0.012), ring(0.885, -0.0255)], "Chrome", angle=30)


def fins(m):
    """Two swept fins behind the gun ring keep the car straight in the air. A missile rack begins at y -1.0."""
    d = bk.detail()
    for s in (-1, 1):
        front, back = (SKIN.above(s * 0.43, y)[0][2] for y in (-0.24, -0.86))
        # Their tips stay below a barrel that is turned backwards and points down 12 degrees.
        fin = C.rounded([(-0.24, front - 0.04), (-0.52, front + 0.026), (-0.75, front + 0.050), (-0.965, front + 0.046), (-0.955, front + 0.004), (-0.885, back + 0.050), (-0.87, back - 0.045), (-0.66, back + 0.05)],
                        [0, 0.2, 0.2, 0.012, 0.03, 0.08, 0, 0.1])
        slot = C.rounded([(-0.62, front - 0.034), (-0.835, front - 0.064), (-0.880, front + 0.004), (-0.70, front + 0.000)], [0.018, 0.02, 0.018, 0.02])
        m.plate(_one_way(fin), 0.032, bk.side_plane(s * 0.43), "TrimPaint", holes=[_one_way(slot)] if d.level < 2 else [], edge=0.010)


def _one_way(outline):
    """The same outline, always counter-clockwise."""
    return outline if C.area(outline) > 0 else outline[::-1]


def wiper(m):
    """One big wiper in the middle of the screen."""
    base, up = SKIN.above(0.0, 0.875)
    m.lathe([(0.036, -0.02), (0.036, 0.018), (0.024, 0.03), (0, 0.032)], base, up, "BlackPlastic", sides=12)
    tip, tip_up = SKIN.above(0.20, 0.61)
    mid, mid_up = SKIN.above(0.09, 0.77)
    m.tube([base + up * 0.02, mid + mid_up * 0.05, tip + tip_up * 0.03], 0.0155, "BlackPlastic", bend=0.1, sides=6)
    blade = [SKIN.above(x, y) for x, y in ((0.085, 0.79), (0.20, 0.61), (0.285, 0.435))]
    m.pipe(C.smooth([p + n * 0.012 for p, n in blade], 3), 0.0155, "BlackPlastic", sides=5)


def rear_grille(m):
    """A black mesh panel closes the cab towards the motor."""
    d = bk.detail()
    outline = C.inset(SKIN.section(REAR_EDGE + 0.03)[::-1], 0.045)
    outline = outline[outline[:, 1] > 0.88]
    holes = []
    if d.level < 2:
        for r in range(4):
            for k in range(-4 + r % 2, 5, 2):
                x, z = k * 0.055, 1.01 + 0.095 * r
                holes.append(C.circle(0.042, 6, (x, z), np.pi / 6))
    m.plate(C.rounded(outline, 0.0), 0.035, bk.front_plane(REAR_EDGE + 0.03), "BlackPlastic", holes=holes, edge=0, angle=30)


def nose(m):
    """Part_Hood: nose with intake, lamp openings, cut-outs for the shock tower, body clips and the emblem."""
    d = bk.detail()
    tower = [P.from_top(C.shape([(s * 0.315, D.FRONT_TOWER_Y - 0.24), (s * 0.80, D.FRONT_TOWER_Y - 0.24), (s * 0.80, D.FRONT_TOWER_Y + 0.125),
                                 (s * 0.36, D.FRONT_TOWER_Y + 0.125)], 0.05)) for s in (-1, 1)]
    cuts = [P.without(f) for f in tower]
    ahead = lambda f: lambda p: np.maximum(f(p), 2.02 - p[:, 1])
    lamps = [ahead(P.from_front(lamp_opening(s))) for s in (-1, 1)]
    cuts += [P.without(f) for f in lamps]
    cuts.append(P.without(ahead(P.from_front(C.shape([(-0.175, 0.835), (0.175, 0.835), (0.135, 0.925), (-0.135, 0.925)], 0.028)))))
    if d.level < 2:
        for s in (-1, 1):
            for k in range(3):
                x, y = s * (0.17 + 0.055 * k), 1.87 - 0.075 * k
                cuts.append(P.without(P.from_top(C.shape([(x - 0.075, y - 0.03 * s), (x + 0.075, y + 0.03 * s), (x + 0.075, y + 0.03 * s + 0.038), (x - 0.075, y - 0.03 * s + 0.038)][:: 1], 0.017))))
    cuts += _post_holes()
    # The lower edge rises over the wishbones.
    sill = P.from_side(C.shape([(0.5, 0.80), (1.20, 0.80), (1.42, 0.90), (1.90, 0.90), (2.06, 0.815), (3, 0.815), (3, 3), (0.5, 3)], 0.03))
    P.panel(m, SKIN, WALL, keep=P.inside(P.half(1, SEAM_Y + 0.007), sill, *cuts), inner="InteriorDark", edge=0.013)
    if d.level > 1:
        return
    # Mesh behind the mouth.
    m.box((0.40, 0.03, 0.12), (0, 2.235, 0.88), "BlackPlastic", round=0.0)
    for k in range(-4, 5):
        m.rod((k * 0.043 - 0.02, 2.262, 0.826), (k * 0.043 + 0.02, 2.262, 0.934), 0.0155, "BrushedSteel", sides=4)
    for s in (-1, 1):
        body_clip(m, *SKIN.above(s * POSTS[0][0], POSTS[0][1]), s)
    if d.level == 0:
        emblem(m)


def lamp_opening(s, grow=0.0):
    """The slanted eye of a headlight, seen from the front (x, z)."""
    points = [(s * 0.225, 0.945 - grow), (s * 0.50, 0.985 - grow), (s * 0.505, 1.055 + grow), (s * 0.27, 1.035 + grow)]
    return C.shape(points, 0.024)


def body_clip(m, at, up, side):
    """The end of a body post with its bent wire clip."""
    d = bk.detail()
    if not d.bolts:
        return
    m.lathe([(0.052, -0.004), (0.052, 0.012), (0.036, 0.016)], at, (0, 0, 1), "BlackPlastic", sides=14 if d.level == 0 else 8)
    if d.level:
        return
    top = np.asarray(at) + (0, 0, 0.045)
    along, across = np.array([side * 0.35, -0.94, 0.0]), np.array([0.94, side * 0.35, 0.0])
    loop = [top - along * 0.04, top + along * 0.05, top + along * 0.105 + across * 0.022, top + along * 0.13, top + along * 0.105 - across * 0.022,
            top + along * 0.055 - across * 0.03, top + along * 0.02 - across * 0.036, top - along * 0.03 - across * 0.03]
    m.pipe(C.smooth(loop, 4), 0.0155, "Chrome", sides=6, ends=("round", "round"))


def emblem(m):
    """The Zipline's badge: a swallow with a lightning tail, cut from a chrome plate on the hood."""
    at, up = SKIN.above(0.0, 1.99)
    base = bk.axis_matrix(at, up, up=(0, 1, 0.3))
    half = [(0.0, 0.075), (0.022, 0.04), (0.105, 0.052), (0.135, 0.03), (0.055, 0.004), (0.03, -0.012)]
    tail = [(0.045, -0.055), (0.012, -0.045), (0.022, -0.1)]
    right = half + tail
    outline = right + [(-x, y) for x, y in reversed(right) if x > 0]
    m.plate(outline[::-1], 0.03, base @ bk.place((0, 0, 0.002)), "Chrome", edge=0.006)


# ---------------------------------------------------------------------------------------------
# Side pods


def _pod(y, out, top, low, inner=0.575, drop=0.0):
    h = top - low
    return [
        (inner, y, top - 0.012 - drop), (inner + (out - inner) * 0.42, y, top + 0.006 - drop), (out - 0.075, y, top - 0.004), (out - 0.018, y, top - 0.055),
        (out + 0.006, y, top - h * 0.30), (out, y, top - h * 0.55), (out - 0.022, y, low + h * 0.22), (out - 0.075, y, low + 0.018), (out - 0.14, y, low), (inner, y, low + 0.004),
    ]


POD = P.Skin([
    _pod(-1.000, 0.935, 1.215, 0.60),
    _pod(-0.930, 0.940, 1.200, 0.595),
    _pod(-0.760, 0.948, 1.172, 0.585),
    _pod(-0.480, 0.950, 1.150, 0.578),
    _pod(-0.160, 0.950, 1.140, 0.575),
    _pod(0.160, 0.948, 1.130, 0.575),
    _pod(0.460, 0.938, 1.118, 0.580),
    _pod(0.720, 0.915, 1.105, 0.590),
    _pod(0.880, 0.890, 1.095, 0.605),
    _pod(0.970, 0.875, 1.085, 0.615),
], inside=(0.55, 0.0, 0.88))


def pod(m):
    """Part_SideRight: a flank with an intake at the front, a slanted tail and a cooling gill."""
    d = bk.detail()
    ends = P.from_side(C.shape([(-0.90, 0.4), (0.80, 0.4), (0.915, 1.4), (-0.965, 1.4)], 0.0))
    gill = C.shape([(-0.72, 0.86), (-0.60, 0.72), (-0.565, 0.72), (-0.665, 0.86), (-0.60, 1.0), (-0.64, 1.0)], 0.012)
    cuts = [P.without(P.from_side(lambda y, z, k=k: gill(y - 0.115 * k, z), 1)) for k in range(3)] if d.level < 2 else []
    P.panel(m, POD, WALL, keep=P.inside(ends, *cuts), inner="InteriorDark", edge=0.013)
    if d.level > 2:
        return
    for y, slope in ((0.74, 0.1), (-0.86, -0.06)):
        # Both ends are closed by a recessed black plate.
        outline = C.inset(POD.section(y)[::-1], 0.045)
        m.plate(outline, 0.03, bk.front_plane(y), "BlackPlastic", edge=0)
    if d.level < 2:
        P.panel(m, POD, 0.03, "BlackPlastic", keep=P.from_side(C.shape([(-0.77, 0.67), (-0.30, 0.67), (-0.30, 1.05), (-0.77, 1.05)], 0.03), 1), lift=-0.05, edge=0)
        # The blade along the sill, in the accent colour.
        blade = [(POD.beside(y, 0.66)[0] + (0.012, 0, -0.012)) for y in (-0.86, -0.5, 0.0, 0.45, 0.76)]
        m.sweep([(-0.030, -0.018), (0.030, -0.018), (0.036, 0.0), (0.024, 0.018), (-0.030, 0.018)], C.smooth(blade, 4 if d.level == 0 else 1), "TrimPaint", up=(0, 0, 1))
    if not d.trinkets:
        return
    # Vanes in the intake.
    outline = C.inset(POD.section(0.80)[::-1], 0.03)
    low, high = outline[:, 1].min(), outline[:, 1].max()
    for z in np.linspace(low + 0.1, high - 0.1, 4):
        m.box((0.27, 0.10, 0.03), (0.725, 0.80, z), "BlackPlastic", round=0.008 if d.level == 0 else 0, turn=(-12, 0, 0))
    for y, z in ((0.66, 1.03), (0.66, 0.70), (-0.80, 1.10), (-0.80, 0.70)):
        hit = POD.beside(y, z)
        H.cross_screw(m, hit[0], hit[1], 0.027, "BrushedSteel")


def pod_left(m):
    pod(m)
    m.move(0, np.diag([-1.0, 1, 1, 1]))
