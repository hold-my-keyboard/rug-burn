# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Longhaul: everything in front of the cab. Butterfly hood, grille, headlamps, fenders, bumper."""

import math

import bigrig_gear as G
import bigrig_kit as K
import bigrig_skin as S
import lh_layout as L
from bigrig_kit import Bag, frame, lerp, smooth, wall
from mathutils import Matrix, Vector

MIRROR = Matrix.Scale(-1, 4, (1, 0, 0))


def stations(a, b, count, tight=0.0, steps=0):
    """Positions from a to b, with `steps` extra ones close to b over the distance `tight`."""
    ys = [lerp(a, b - tight, i / count) for i in range(count + 1)]
    return ys + [b - tight * (1 - math.sin(math.pi / 2 * i / steps)) for i in range(1, steps + 1)]


# ---------------------------------------------------------------------------------------------
# Hood


def hood_skin():
    def section(y):
        # the front edge rolls in towards the grille
        d = max(0.0, y - (L.HOOD_Y1 - 0.09))
        pull = 0.09 - math.sqrt(max(0.09**2 - d * d, 0.0))
        return [(x, y, z) for x, z in L.hood_section(y, -pull * 0.8)]

    return S.Skin([section(y) for y in stations(L.HOOD_Y0, L.HOOD_Y1, 16, 0.09, 5)], closed=False, inside=(0, 3, 2.2))


def hood_part():
    """The butterfly hood: two top panels on a piano hinge, two side panels with louvres."""
    skin = hood_skin()
    cuts = Bag()
    side = (-1, 0, 0)
    y0, y1 = L.HOOD_Y0 + 0.12, L.HOOD_Y1 - 0.2
    # crease line between top and side panel, both sides
    for sx in (-1, 1):
        line = [(sx * 2, y, L.hood_belt(y)) for y in stations(L.HOOD_Y0 + 0.01, L.HOOD_Y1 - 0.01, 30)]
        pts, nn = S.beyond(*skin.trace(line, (-sx, 0, 0)))
        S.add_groove(cuts, pts, nn, closed=False, width=0.028)
        # side panel outline
        panel = K.fillet(
            [(sx * 2, y0, 2.12), (sx * 2, y1, 2.12), (sx * 2, y1, L.hood_belt(y1) - 0.11), (sx * 2, y0, L.hood_belt(y0) - 0.11)], 0.12, 5
        )
        pts, nn = skin.trace(panel, (-sx, 0, 0), step=0.14, closed=True)
        S.add_groove(cuts, pts, nn, width=0.026, depth=0.04)
    shell = S.boolean(skin.shell("hood", 0.07, "BodyPaint", "BlackPlastic"), cuts)
    bag = Bag().absorb(S.relax(shell))

    right = Bag()
    # louvres in two groups, their mouths dark
    for group in (0, 1):
        for i in range(9):
            y = 1.78 + group * 1.42 + i * 0.135
            h = L.hood_belt(y) - 2.5
            louvre(right, skin, y, 2.25 + h / 2, 0.095, h)
    # rivets around the panel and along the crease
    for z_of, a, b in (
        (lambda y: L.hood_belt(y) - 0.18, y0 + 0.12, y1 - 0.12),
        (lambda y: 2.19, y0 + 0.12, y1 - 0.12),
        (lambda y: L.hood_belt(y) + 0.09, L.HOOD_Y0 + 0.1, L.HOOD_Y1 - 0.16),
    ):
        pts, nn = skin.trace([(2, y, z_of(y)) for y in stations(a, b, 24)], side)
        S.rivet_line(right, "Chrome", pts, nn, 0.23, r=0.031, h=0.024)
    # chrome belt line just under the crease
    pts, nn = skin.trace([(2, y, L.hood_belt(y) + 0.0) for y in stations(L.HOOD_Y0 + 0.02, L.HOOD_Y1 - 0.12, 30)], side)
    right.sweep("Chrome", S.strip(0.05, 0.035, 0.05), pts, nn, taper_ends=3)
    # two over-centre latches and a grab handle per side
    for y in (1.72, 4.32):
        latch(right, skin, y, 2.12)
    a, na = skin.cast((3, 2.9, 2.3), side)
    b, _ = skin.cast((3, 3.22, 2.3), side)
    right.tube("Chrome", [a - na * 0.03, a + na * 0.1, b + na * 0.1, b - na * 0.03], 0.024, 8, corner=0.05)
    for p in (a, b):
        right.cyl("Chrome", p - na * 0.02, p + na * 0.02, 0.045, sides=10, bevel=0.008)
    bag.both(right)
    hinge(bag, skin)
    ornament(bag)
    return bag, [skin]


def louvre(bag, skin, y, z, w, h):
    """A pressed louvre: a raised blade that opens to the rear over a dark slot."""
    at, n = skin.cast((3, y, z), (-1, 0, 0))
    m = wall(at, n)
    m = m @ Matrix.Translation((0, 0, -0.012))
    rings = []
    # sections from bottom to top; local x runs forward on the right side
    for t, s in ((0.0, 0.05), (0.06, 0.65), (0.17, 1.0), (0.83, 1.0), (0.94, 0.65), (1.0, 0.05)):
        v = (t - 0.5) * h
        d = 0.055 * s
        prof = [(-w / 2, 0.0), (w * 0.4, 0.0), (w * 0.12, d * 0.75), (-w * 0.22, d), (-w * 0.5, d * 0.85)]
        rings.append([m @ Vector((x, v, q)) for x, q in prof])
    bag.loft("BodyPaint", rings, hidden=True)
    bag.box("InteriorDark", (-w * 0.5, 0, 0.016), (0.012, h * 0.86, 0.034), 0.0, m=m)


def latch(bag, skin, y, z):
    """Toggle latch over the lower edge of the side panel."""
    at, n = skin.cast((3, y, z), (-1, 0, 0))
    m = wall(at, n)
    bag.box("Chrome", (0, 0.1, 0.0), (0.11, 0.1, 0.05), 0.012, m=m)
    bag.box("Chrome", (0, -0.1, 0.0), (0.12, 0.12, 0.05), 0.012, m=m)
    bag.box("Chrome", (0, -0.02, 0.035), (0.07, 0.27, 0.026), 0.01, m=m)
    bag.cyl("Chrome", m @ Vector((-0.065, -0.1, 0.03)), m @ Vector((0.065, -0.1, 0.03)), 0.022, sides=8, bevel=0.005)
    for sx in (-1, 1):
        bag.rivet("ZincAlloy", m @ Vector((sx * 0.035, 0.12, 0.025)), n, 0.014, 0.01, 6)


def hinge(bag, skin):
    """The piano hinge down the middle of the hood: a chrome bead with knuckles."""
    a, b = L.HOOD_Y0 + 0.05, L.HOOD_Y1 - 0.1
    pts, nn = skin.trace([(0, y, 5) for y in stations(a, b, 14)], (0, 0, -1))
    bag.sweep("Chrome", S.strip(0.16, 0.018), pts, nn)
    count = 20
    for i in range(count):
        y0, y1 = lerp(a, b, (i + 0.06) / count), lerp(a, b, (i + 0.94) / count)
        p, q = skin.cast((0, y0, 5), (0, 0, -1))[0], skin.cast((0, y1, 5), (0, 0, -1))[0]
        lift = Vector((0, 0, 0.016))
        bag.cyl("Chrome", p + lift, q + lift, 0.03, sides=8, bevel=0.0)


def ornament(bag):
    """The maker's mark of both rigs: a snail with its house, leaning into the wind."""
    y, z = L.HOOD_Y1 - 0.2, L.hood_top(L.HOOD_Y1 - 0.2) - 0.01
    G.snail(bag, "Chrome", frame((0, y, z), (0, 0, 1), (1, 0, 0)), 0.36)


# ---------------------------------------------------------------------------------------------
# Grille


def arch(y, z0, grow, n_side=6):
    """Closed outline of the grille in the (x, z) plane: straight sides under an arched top."""
    hw = L.hood_half_width(L.HOOD_Y1) + grow
    top = L.hood_top(L.HOOD_Y1) + grow
    half = K.shoulder(hw, top, 0.42 + grow * 0.5, 0.09, 8, 6)
    pts = [(0.0, z0), (hw * 0.5, z0), (hw - 0.03, z0)] + [(hw, lerp(z0 + 0.04, half[0][1], i / n_side)) for i in range(n_side)] + half
    return [(x, y, z) for x, z in pts] + [(-x, y, z) for x, z in reversed(pts[1:-1])]


def grille():
    """Chrome shell with a softly pointed face, vertical blades and a dark core behind."""
    bag = Bag()
    prow, z0 = 0.1, L.GRILLE_Z0
    face = L.HOOD_Y1 + 0.13

    def bent(ring, amount=1.0):
        # the face comes forward in the middle and leans back a little towards the top
        return [(x, y + amount * (prow * (1 - min(1, abs(x) / 0.95)) - 0.03 * (z - 1.5)), z) for x, y, z in ring]

    # surround: a rolled frame, from the hood edge round to the inside of the opening
    prof = [(0.045, -0.16), (0.065, -0.05), (0.06, 0.03), (0.03, 0.085), (-0.03, 0.1), (-0.09, 0.085), (-0.125, 0.04), (-0.13, -0.06)]
    rings = [bent(arch(face + dy, z0 - g * 0.6, g), smooth((dy + 0.16) / 0.12)) for g, dy in prof]
    bag.loft("Chrome", rings, caps=False, wrap=True)
    # dark core and its mesh
    core = bent(arch(face - 0.13, z0 + 0.05, -0.1))
    back = [(x, y - 0.12, z) for x, y, z in core]
    bag.loft("InteriorDark", [back, core])
    # blades: slim drops, deeper than wide
    top_of = _arch_height(face, -0.115)
    count = 17
    for i in range(count):
        x = lerp(-0.7, 0.7, i / (count - 1))
        if abs(x) < 0.05:
            continue
        zt = top_of(x)
        blade = [(0.0, 0.055), (0.013, 0.02), (0.016, -0.03), (0.0, -0.07), (-0.016, -0.03), (-0.013, 0.02)]
        rings = []
        for z in (z0 + 0.06, lerp(z0, zt, 0.5), zt + 0.03):
            y = face + prow * (1 - min(1, abs(x) / 0.95)) - 0.03 * (z - 1.5) - 0.01
            rings.append([(x + dx, y + dy, z) for dx, dy in blade])
        bag.loft("Chrome", rings)
    # the spine in the middle carries the badge
    spine = [(0.05, -0.08), (0.05, 0.05), (0.025, 0.1), (-0.025, 0.1), (-0.05, 0.05), (-0.05, -0.08)]
    rings = []
    for z in (z0 + 0.02, 2.2, 2.7, top_of(0) + 0.06):
        y = face + prow - 0.03 * (z - 1.5) - 0.01
        rings.append([(dx, y + dy, z) for dx, dy in spine])
    bag.loft("Chrome", rings)
    # two cross bars tie the blades together
    for z in (1.98, 2.52):
        pts = [(x, face + prow * (1 - abs(x) / 0.95) - 0.03 * (z - 1.5) - 0.02, z) for x in [lerp(-0.76, 0.76, i / 12) for i in range(13)]]
        bag.tube("Chrome", pts, 0.02, 6)
    G.badge(bag, frame((0, face + prow - 0.03 * 1.0 + 0.09, 2.56), (0, 1, 0), (1, 0, 0)), 0.17)
    return bag


def _arch_height(y, grow):
    """Function that gives the height of the arched outline over a place x."""
    pts = [(x, z) for x, _, z in arch(y, 0, grow) if z > 2.0 and x >= -1e-6]

    def at(x):
        x = abs(x)
        for (x0, z0), (x1, z1) in zip(pts, pts[1:]):
            if x1 <= x <= x0 and x0 - x1 > 1e-6:
                return lerp(z0, z1, (x - x0) / (x1 - x0))
        return pts[0][1]

    return at


# ---------------------------------------------------------------------------------------------
# Fenders


def fender_rings(count=34):
    """The cross-section at even steps along the fender line, right side."""
    from bigrig_kit import resample

    line = [Vector((0, y, z)) for y, z in L.FENDER_LINE]
    fine = []
    # a smooth curve through the points of the layout
    for i in range(len(line) - 1):
        p0, p1, p2, p3 = line[max(i - 1, 0)], line[i], line[i + 1], line[min(i + 2, len(line) - 1)]
        for s in range(8):
            t = s / 8
            fine.append(0.5 * ((2 * p1) + (p2 - p0) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t + (3 * p1 - p0 - 3 * p2 + p3) * t**3))
    fine.append(line[-1])
    path = resample(fine, 100)
    total = sum((b - a).length for a, b in zip(path, path[1:]))
    path = _even(path, total, count)
    ts = K.tangents(path)
    rings = []
    for i, (p, t) in enumerate(zip(path, ts)):
        out = Vector((0, t.z, -t.y))
        if out.z < 0 and out.y < 0:
            out = -out
        out = Vector((0, -t.z, t.y))
        out = out if out.dot(p - Vector((0, L.FRONT_Y, 0.9))) > 0 else -out
        rings.append([Vector((x, 0, 0)) + p + out * d for x, d in L.fender_section(i / count)])
    return rings, path


def _even(path, total, count):
    out, walked, k = [path[0]], 0.0, 0
    for i in range(1, count):
        goal = total * i / count
        while walked + (path[k + 1] - path[k]).length < goal:
            walked += (path[k + 1] - path[k]).length
            k += 1
        out.append(path[k].lerp(path[k + 1], (goal - walked) / (path[k + 1] - path[k]).length))
    return out + [path[-1]]


def fenders():
    """Both front fenders with their inner walls, wire edge and running boards."""
    rings, path = fender_rings()
    skin = S.Skin(rings, closed=False, inside=(1.35, L.FRONT_Y - 0.3, 1.0))
    right = Bag().absorb(S.relax(skin.shell("fender", 0.05, "BodyPaint", "BlackPlastic")))
    wire_edge(right, rings)
    # raised speed line on the crown, from the lamp to the running board, where a chrome sill ends it
    board = len(rings) - 8
    speed_line(right, skin, [r[6] for r in rings[11 : board + 1]])
    sill = [skin.near(p)[:2] for p in rings[board][2:14]]
    right.sweep("Chrome", S.strip(0.06, 0.04), [a for a, _ in sill], [b for _, b in sill])
    # tread strips on the running board
    for k in (2, 4, 6, 8, 10):
        hits = [skin.near(rings[i][k])[:2] for i in (board + 1, board + 3, len(rings) - 1)]
        right.sweep("TireRubber", [(-0.034, -0.02), (0.034, -0.02), (0.026, 0.022), (-0.026, 0.022)], [a for a, _ in hits], [b for _, b in hits])
    # inner wall between the wheel and the engine
    wall_line = [(y, z - 0.27) for _, y, z in path if y > 2.35]
    low = 1.42
    outline = [(y, max(z, low + 0.05)) for y, z in wall_line] + [(2.36, low), (path[0].y - 0.12, low)]
    m = Matrix(((0, 0, 1, 0.84), (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
    right.prism("BlackPlastic", outline, m, 0.06, 0.0)
    bag = Bag().both(right)
    return bag, [skin, mirrored(rings)]


def wire_edge(bag, rings, r=0.034):
    """The rolled edge of a fender: one bead across the front, along the lip and across the rear."""

    def pulled_in(ring):
        return [Vector((min(p.x, ring[-1].x - r / 2), p.y, p.z)) for p in ring]

    lip = [pulled_in(ring)[-1] for ring in rings[1:-1]]
    bag.tube("BodyPaint", pulled_in(rings[0]) + lip + pulled_in(rings[-1])[::-1], r, 7)


def speed_line(bag, skin, path):
    """A stripe in the accent colour between two chrome wires along the crown of a fender."""
    hits = [skin.near(p)[:2] for p in path]
    bag.sweep("TrimPaint", [(-0.06, -0.02), (0.06, -0.02), (0.045, 0.026), (-0.045, 0.026)], [a for a, _ in hits], [b for _, b in hits])
    for off in (-0.09, 0.09):
        hits = [skin.near(p + Vector((off, 0, 0)))[:2] for p in path]
        bag.sweep("Chrome", [(-0.018, -0.02), (0.018, -0.02), (0.0, 0.03)], [a for a, _ in hits], [b for _, b in hits])


def mirrored(rings):
    """The left twin of a skin, for shading."""
    return S.Skin([[Vector((-p[0], p[1], p[2])) for p in r] for r in rings], closed=False, inside=(-1.35, L.FRONT_Y - 0.3, 1.0))


# ---------------------------------------------------------------------------------------------
# Headlamps and bumper


def headlamps():
    """Bullet lamps that rest on the fenders, with bowl, lens, bezel and a marker on top."""
    right = Bag()
    c = Vector((L.LAMP_X, L.HEADLIGHTS[1].y, L.HEADLIGHTS[1].z))
    m = frame(c, (0, 1, 0), (1, 0, 0))
    r = 0.29
    shell = [(0.0, -1.02), (0.035, -1.0), (0.085, -0.92), (0.15, -0.76), (0.21, -0.55), (0.26, -0.32), (0.285, -0.12), (0.29, 0.0)]
    shell += [(0.27, 0.0), (0.262, -0.03), (0.25, -0.12)]
    right.lathe("BodyPaint", shell, sides=32, m=m)
    # chrome bezel, reflector bowl and lens with ribs
    bezel = [(r - 0.045, -0.02), (r + 0.012, -0.05), (r + 0.026, -0.02), (r + 0.024, 0.03), (r + 0.006, 0.055), (r - 0.03, 0.052), (r - 0.05, 0.03)]
    right.lathe("Chrome", bezel, sides=32, loop=True, m=m)
    G.lamp_bowl(right, m @ Matrix.Translation((0, 0, 0.028)), r - 0.045, 0.1, 30)
    # chrome comb that follows the back of the shell
    back = [(q, h) for q, h in shell if -0.95 < h < -0.02 and q > 0.06]
    pts = [c + Vector((0, h, q)) for q, h in back]
    right.sweep("Chrome", S.strip(0.045, 0.035, 0.03), pts, [(0, -0.3, 1)] * len(pts), taper_ends=2)
    return Bag().both(right)


def bumper():
    """The big chrome bumper: a deep pressed bar, swept back at the ends, with lamps, tow pins and plate."""
    bag = Bag()
    zc = 0.94
    line = [(-1.7, 5.0), (-1.63, 5.16), (-1.35, 5.28), (-0.88, 5.345), (0, L.BUMPER_Y - 0.06), (0.88, 5.345), (1.35, 5.28), (1.63, 5.16), (1.7, 5.0)]
    path = [Vector((x, y - 0.1, zc)) for x, y in K.fillet(line, 0.5, 5, closed=False)]
    path = K.resample(path, 0.21)
    # cross-section: (up, out), from the lower return over the face to the upper return
    prof = [(-0.33, -0.1), (-0.365, 0.02), (-0.35, 0.085), (-0.29, 0.115), (-0.1, 0.135), (0.0, 0.155), (0.1, 0.135), (0.29, 0.115), (0.35, 0.085), (0.365, 0.02)]
    prof += [(0.33, -0.1), (0.3, -0.1), (0.32, 0.02), (0.28, 0.06), (0.0, 0.085), (-0.28, 0.06), (-0.32, 0.02), (-0.3, -0.1)]
    rings = []
    for p, t in zip(path, K.tangents(path)):
        out = Vector((t.y, -t.x, 0))
        out = out if out.y > 0 or abs(out.y) < 1e-3 else -out
        if out.dot(p - Vector((0, 3.0, zc))) < 0:
            out = -out
        rings.append([p + Vector((0, 0, u)) + out * v for u, v in prof])
    bag.loft("Chrome", rings)
    skin = S.Skin([r[2:9] for r in rings], closed=False, inside=(0, 4, zc))

    right = Bag()
    # fog lamp on a short barrel
    at, n = skin.cast((1.12, 8, zc), (0, -1, 0))
    m = frame(at, n, (1, 0, 0))
    right.lathe("Chrome", [(0.1, -0.02), (0.2, -0.02), (0.196, 0.04), (0.166, 0.066), (0.137, 0.052), (0.137, 0.0)], sides=28, loop=True, m=m)
    G.lamp_bowl(right, m @ Matrix.Translation((0, 0, 0.052)), 0.134, 0.046, 24)
    # bolts, tow pin with ring, over-rider
    for x, z in ((0.62, 0.23), (0.62, -0.23), (1.46, 0.2), (1.46, -0.2)):
        p, q = skin.cast((x, 8, zc + z), (0, -1, 0))
        right.bolt("ZincAlloy", p, q, 0.04, 0.035)
    p, q = skin.cast((0.78, 8, zc), (0, -1, 0))
    right.box("Chrome", (0, 0, 0.025), (0.12, 0.8, 0.14), 0.04, m=wall(p, q))
    G.lifting_eye(right, Vector((0.38, 5.29, zc + 0.33)), Vector((0, 0, 1)), 1.4)
    bag.both(right)
    # number plate
    p, q = skin.cast((0, 8, zc - 0.03), (0, -1, 0))
    m = wall(p, q)
    bag.prism("ColorPlastic#e9e4d2", K.rrect(0.86, 0.36, 0.05), m, 0.035, 0.01)
    bag.prism("Chrome", K.rrect(0.94, 0.44, 0.07), m @ Matrix.Translation((0, 0, -0.012)), 0.032, 0.01)
    bag.text("BlackPlastic", "HAUL 64", m @ Matrix.Translation((0, -0.01, 0.034)), 0.19, 0.02)
    for sx in (-1, 1):
        bag.screw("ZincAlloy", m @ Vector((sx * 0.37, 0.125, 0.034)), q, 0.018, 0.012)
    return bag


def bumper_mounts():
    """What is left on the frame when the bumper is gone: horns with slotted holes, spreader tube, tow eye."""
    right = Bag()
    right.box("BlackPlastic", (L.RAIL_X, 4.98, 1.12), (0.12, 0.42, 0.66), 0.03)
    right.box("ZincAlloy", (L.RAIL_X, 5.17, 1.0), (0.3, 0.04, 0.44), 0.015)
    for z in (0.88, 1.12):
        right.bolt("ZincAlloy", (L.RAIL_X, 5.19, z), (0, 1, 0), 0.04, 0.035)
    bag = Bag().both(right)
    bag.cyl("BlackPlastic", (-0.62, 4.98, 1.0), (0.62, 4.98, 1.0), 0.08, sides=14)
    return bag
