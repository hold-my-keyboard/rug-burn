# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The made bed: mattress, fitted sheet, two pillows, the quilt that slid off at one corner, and the foam
mat below that corner, which makes a slide down to the floor. Everything is one piece.

Origin: floor level under the middle of the `BED` box of arena_bedroom/src/plan.rs. +Y is the headboard
(north in the game), +X the room side. The landscape itself (hills, valley, slide) is in bedshape.py;
here the pillows are blown up and the quilt falls over all of it. The collision shape is then measured from
the finished model, so it cannot disagree with what you see. `tools/game model soft/bedding --preview`

For experiments: `-- reuse=1` keeps the last simulation, `squeeze=0.9 bending=12 seed=7` change it.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402
from mathutils import Vector  # noqa: E402
from mathutils.bvhtree import BVHTree  # noqa: E402

import bedshape as bed  # noqa: E402
import clothsim as cs  # noqa: E402
import cushions  # noqa: E402
import softlib as sl  # noqa: E402

tk = sl.tk
OPT = sl.options()

# ---- quilt ------------------------------------------------------------------------------------
PATCH = 15.0  # stitched squares, the same grid as the printed pattern (4 x 4 per 60 cm tile)
QUILT_W, QUILT_L = 150.0, 180.0  # across the bed and along it, whole patches
QUILT_TURN = np.radians(OPT.get("turn", 4.0))  # it lies a little crooked
QUILT_CENTRE = np.array([OPT.get("cx", 16.0), OPT.get("cy", -9.5)])  # middle of the flat quilt
SIM_STEP = 2.5  # grid of the simulation
FINE = 13  # vertices per patch side in the model, so seams lie on vertices
SQUEEZE = OPT.get("squeeze", 0.92)  # pushed together this much before it falls: makes the folds
SEAM_DEPTH = 0.55  # stitching pulls the quilt down along a narrow line; wheels roll over it
SEAM_REACH = 1.5  # half width of that line's dent
PUFF = 0.3  # and the filling lifts the middle of a square
SLIDE_HEM = 34.0  # the quilt thins out this far before its hem on the slide
HEM = 1.0  # width of the binding
SHEET_Z = bed.MAT_Z1 + 0.35

# ---- pillows ----------------------------------------------------------------------------------
PILLOW_SIZE = (48.0, 37.0)
PILLOWS = [  # x, y, turn, pressure, seed, colour
    (-24.6, 76.5, 0.05, 23.0, 3, "#f4ead6"),
    (25.0, 75.0, -0.10, 18.0, 8, "#e9a23b"),
]

# ---- mat --------------------------------------------------------------------------------------
MAT_T = 3.0
MAT_PANELS = [(-16.0, 14.0, "#2f5fa8"), (14.0, 44.0, "#e8722a"), (44.0, 74.0, "#efe2c4"), (74.0, 104.0, "#2a8c82"),
              (104.0, 134.5, "#eab531")]


def solid_block(gx, gy, z, bottom):
    """Closed block under a height grid: vertices and faces for a collider."""
    n, m = z.shape
    top = np.stack([gx, gy, z], -1).reshape(-1, 3)
    faces = [tuple(f) for f in sl.grid_faces(n, m)]
    border = [(i, 0) for i in range(n)] + [(n - 1, j) for j in range(1, m)]
    border += [(i, m - 1) for i in range(n - 2, -1, -1)] + [(0, j) for j in range(m - 2, 0, -1)]
    ids = [i * m + j for i, j in border]
    low = top[ids].copy()
    low[:, 2] = bottom
    k, base = len(ids), len(top)
    faces += [(ids[a], base + a, base + (a + 1) % k, ids[(a + 1) % k]) for a in range(k)]
    return np.vstack([top, low]), faces


def mat_top(s):
    """Top of the foam mat: the slide itself where it is bare, a little lower where the quilt covers it."""
    return bed.slide_height(s) - 1.9 * sl.smoothstep(80.0, 45.0, s)


def on_mat(points):
    """Bends points given as (along, across, height over the mat's top) onto the slide."""
    s, t, w = np.asarray(points, float).T
    z = mat_top(s)
    slope = (mat_top(s + 0.05) - mat_top(s - 0.05)) / 0.1
    length = np.sqrt(1.0 + slope**2)
    s, z = s - w * slope / length, z + w / length
    x = bed.SLIDE_TOP[0] + s * bed.SLIDE_DIR[0] + t * bed.SLIDE_SIDE[0]
    y = bed.SLIDE_TOP[1] + s * bed.SLIDE_DIR[1] + t * bed.SLIDE_SIDE[1]
    return np.stack([x, y, np.maximum(z, 0.02)], -1)


def make_pillows():
    """The two pillows where they lie, as (verts, faces, uv, seam, colour)."""
    out = []
    for x, y, turn, pressure, seed, color in PILLOWS:
        p, faces, uv, seam = cushions.pillow(*PILLOW_SIZE, pressure=pressure, step=1.0, seed=seed)
        # A dent where a head was.
        d = np.exp(-(((p[:, 0] - 2.0) / 11.0) ** 2) - ((p[:, 1] - 3.0) / 8.0) ** 2)
        p[:, 2] -= 1.6 * d * sl.smoothstep(3.0, 7.0, p[:, 2])
        c, s = np.cos(turn), np.sin(turn)
        p = np.stack([x + p[:, 0] * c - p[:, 1] * s, y + p[:, 0] * s + p[:, 1] * c, p[:, 2] + SHEET_Z - 0.25], -1)
        out.append((p, faces, uv, seam, color))
        print(f"  pillow {p[:, 2].max() - SHEET_Z:.1f} high")
    return out


def simulate_quilt(pillows):
    """Drops the quilt over the bed and returns (grid positions of its middle layer, flat grid)."""
    nu, nv = int(round(QUILT_W / SIM_STEP)) + 1, int(round(QUILT_L / SIM_STEP)) + 1
    u, v = np.linspace(-QUILT_W / 2, QUILT_W / 2, nu), np.linspace(-QUILT_L / 2, QUILT_L / 2, nv)
    gu, gv = np.meshgrid(u, v, indexing="ij")
    flat = np.stack([gu, gv, 0 * gu], -1).reshape(-1, 3)
    c, s = np.cos(QUILT_TURN), np.sin(QUILT_TURN)
    start = np.empty_like(flat)
    start[:, 0] = QUILT_CENTRE[0] + SQUEEZE * (flat[:, 0] * c - flat[:, 1] * s)
    start[:, 1] = QUILT_CENTRE[1] + SQUEEZE * (flat[:, 0] * s + flat[:, 1] * c)
    start[:, 2] = 70.0 + 1.5 * sl.fbm(flat / 19.0 + 3.0, 3, seed=int(OPT.get("seed", 4)))

    sim = cs.ClothSim(0.02)
    half = bed.QUILT_T / 2
    xs, ys = np.arange(-50.0, 52.1, 2.0), np.arange(-98.5, 98.6, 2.0)
    gx, gy = np.meshgrid(xs, ys, indexing="ij")
    verts, faces = solid_block(gx, gy, bed.bed_top(gx, gy) - bed.QUILT_T, bed.MAT_Z0)
    sim.collider("Bed", verts, faces, gap=half, friction=OPT.get("friction", 25.0))
    for p, f, *_ in pillows:
        sim.collider("Pillow", p, f, gap=half * 0.6, friction=25.0)
    n, m = 51, 9
    top = np.stack(np.meshgrid(np.linspace(-16.0, 134.0, n), np.linspace(-17.0, 17.0, m), [0.0], indexing="ij"), -1).reshape(-1, 3)
    verts = np.vstack([on_mat(top), on_mat(top - [0.0, 0.0, MAT_T])])
    faces = list(sl.grid_faces(n, m)) + list(sl.grid_faces(n, m, flip=True) + n * m)
    for i in range(n - 1):
        for a, b in (((i + 1) * m, i * m), (i * m + m - 1, (i + 1) * m + m - 1)):
            faces.append((a, b, b + n * m, a + n * m))
    sim.collider("Mat", verts, faces, gap=half * 0.8, friction=40.0)
    sim.box("Rail", (51.0, -99.0, 18.0), (55.0, 99.0, 30.0), gap=half)
    sim.box("Wall", (-60.0, -110.0, 0.0), (-57.0, 110.0, 80.0), gap=half)
    for sy in (-1, 1):
        sim.box("Post", (48.0, -106.0 if sy < 0 else 99.0, 0.0), (55.0, -99.0 if sy < 0 else 106.0, 62.0), gap=half)
    sim.box("Foot", (-55.0, -104.0, 10.0), (55.0, -100.5, 60.0), gap=half)
    sim.floor(0.0, gap=half)
    obj = sim.cloth(
        "Quilt", start, sl.grid_faces(nu, nv), rest=flat, thickness=bed.QUILT_T, mass=0.5, tension=20.0, compression=20.0,
        shear=8.0, bending=OPT.get("bending", 10.0), quality=6, air=1.0, friction=20.0, self_collision=False,
    )
    before = [start]

    def watch(frame, p):
        print(f"  frame {frame}: lowest {p[:, 2].min():.1f}, {cs.settle_report(before[0], p)}")
        before[0] = p

    sim.run(int(OPT.get("frames", 90)), watch)
    p = sim.positions(obj)
    sim.close()
    return p.reshape(nu, nv, 3), flat.reshape(nu, nv, 3)


def thinning(p, edge):
    """0 at the hem, 1 where the quilt has its full thickness. On the slide it thins out over a long way, or cars
    would meet a kerb half way up."""
    s, t = bed.slide_coords(p[:, 0], p[:, 1])
    on_slide = sl.smoothstep(4.0, 16.0, s) * sl.smoothstep(bed.SLIDE_HALF + 6.0, bed.SLIDE_HALF, np.abs(t))
    share = np.clip(edge / sl.lerp(14.0, SLIDE_HEM, on_slide), 0.0, 1.0)
    return sl.lerp(sl.smoothstep(0.0, 1.0, share), share, 0.6 * on_slide)


def settle_on_mat(p, thin):
    """Presses the hem flat onto the mat."""
    s, t = bed.slide_coords(p[:, 0], p[:, 1])
    height = p[:, 2] - mat_top(s)
    near = (s > 14.0) & (np.abs(t) < bed.SLIDE_HALF + 0.5) & (height < 6.0)
    flat = 0.3 + (np.maximum(height, 0.3) - 0.3) * thin
    p = p.copy()
    p[near, 2] = mat_top(s[near]) + flat[near]
    return p


def quilt_object(middle, flat):
    """The visible quilt: puffed squares between stitched seams, thin at the hem, bound with tape, with a
    plain lining. The underside is left out where it lies on the bed."""
    nu, nv = int(round(QUILT_W / PATCH * FINE)) + 1, int(round(QUILT_L / PATCH * FINE)) + 1
    middle = sl.relax(middle, 0.5, int(OPT.get("relax", 2)))
    p, rest = sl.refine(middle, nu, nv).reshape(-1, 3), sl.refine(flat, nu, nv).reshape(-1, 3)
    uv = rest[:, :2] + [QUILT_W / 2, QUILT_L / 2]
    edge = np.minimum.reduce([uv[:, 0], uv[:, 1], QUILT_W - uv[:, 0], QUILT_L - uv[:, 1]])
    thin = thinning(p, edge)
    p = settle_on_mat(p, thin)
    half = bed.QUILT_T / 2 * (0.2 + 0.8 * thin)
    seam = np.abs((uv + PATCH / 2) % PATCH - PATCH / 2)  # distance to the nearest line, both ways
    dent = np.maximum(np.exp(-(seam[:, 0] / SEAM_REACH) ** 2), np.exp(-(seam[:, 1] / SEAM_REACH) ** 2))
    dome = np.sin(np.pi * uv[:, 0] / PATCH) ** 2 * np.sin(np.pi * uv[:, 1] / PATCH) ** 2
    inside = sl.smoothstep(0.5, 4.0, edge)
    # Little puckers run away from the stitches.
    pucker = sl.fbm(rest / [2.6, 2.6, 1.0], 2, seed=22) * np.exp(-seam.min(axis=1) / 2.5)
    wrinkle = 0.2 * sl.fbm(rest / [6.0, 6.0, 1.0], 3, seed=21) + 0.14 * pucker
    up = half + inside * (PUFF * (0.35 + 0.65 * thin) * dome**0.5 - SEAM_DEPTH * dent + wrinkle * (1.0 - 0.6 * dent))
    down = half * 0.9 - inside * 0.3 * dent
    verts, faces, front = sl.thicken(p, sl.grid_faces(nu, nv), up, down)
    hidden = (np.abs(p[:, 0]) < 45.0) & (np.abs(p[:, 1]) < 94.0)
    hidden = np.concatenate([np.zeros(front, bool), hidden])
    band = np.concatenate([edge, edge]) < HEM + 0.2
    slots = np.where((faces >= front).all(axis=1), 2, 0)
    slots[band[faces].all(axis=1)] = 1
    keep = ~hidden[faces].all(axis=1)
    slot_names = [("Quilt", None), ("BedSheet", "#e8a13a"), ("BedSheet", "#c3d0e4")]
    obj = sl.make_mesh("Quilt", verts, faces[keep], face_slots=(slot_names, slots[keep]))
    sl.set_uv(obj, np.vstack([uv, uv * [-1, 1]]))
    return obj


def sheet_object():
    """The fitted sheet: tight in the middle, wrinkles running into the corners, elastic puckers below."""
    count = 260
    hx, hy, r = bed.MAT_HX, bed.MAT_HY, 5.0
    edge = 2.6
    loops = []
    for inset in (47.0, 38.0, 31.0, 26.0, 22.0, 18.0, 15.0, 12.0, 9.5, 7.0, 5.0, 3.5, edge):
        loops.append(sl.rounded_rect(hx - inset, hy - inset, max(r - inset, 1.5), SHEET_Z, count))
    for a in np.linspace(0, 0.5 * np.pi, 6)[1:]:
        loops.append(sl.rounded_rect(hx - edge + edge * np.sin(a), hy - edge + edge * np.sin(a), r, SHEET_Z - edge * (1 - np.cos(a)), count))
    for z in np.linspace(SHEET_Z - edge, 30.4, 9)[1:]:
        loops.append(sl.rounded_rect(hx, hy, r, z, count))
    loops.append(sl.rounded_rect(hx - 0.9, hy - 0.9, r, 29.7, count))
    loops = np.array(loops)[::-1]
    x, y, z = np.moveaxis(loops, -1, 0)
    corner = sl.smoothstep(28.0, 50.0, np.abs(x)) * sl.smoothstep(62.0, 98.0, np.abs(y))
    turn = np.arctan2(np.abs(y) - 60.0, np.abs(x) - 10.0)
    lines = sl.fbm(np.stack([turn * 5.0 * np.sign(x * y) + 9.0, np.hypot(x, y) / 60.0, np.sign(y) * 3.0], -1), 3, seed=5)
    ripple = sl.fbm(np.stack([x / 9.0, y / 5.0, 0 * x], -1), 3, seed=6)
    flat = sl.smoothstep(0.0, 4.0, z - (SHEET_Z - edge) + 1.0)
    loops[..., 2] += flat * (0.7 * corner * lines + 0.28 * ripple)
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(loops[0, :, :2], axis=0), axis=1))])
    down = np.clip((SHEET_Z - edge - z) / 15.0, 0.0, 1.0)
    pucker = np.sin(along / 1.05 + 3.0 * sl.vnoise(np.stack([along / 13.0, 0 * along, 0 * along], -1), 2)) + 0.6 * sl.vnoise(np.stack([along / 1.7, 0 * along + 5, 0 * along], -1), 4)
    out = np.stack([x, y], -1) / np.maximum(np.hypot(x / hx, y / hy)[..., None], 1e-6)
    out = np.stack([np.sign(x) * (np.abs(x) > hx - 1.2), np.sign(y) * (np.abs(y) > hy - 1.2)], -1)
    loops[..., :2] += out * (0.30 * down**1.3 * pucker)[..., None]
    verts, faces = sl.skin(loops)
    # Leave out what the quilt covers.
    covered = (np.abs(verts[:, 0]) < 38.0) & (verts[:, 1] < 42.0) & (verts[:, 1] > -74.0)
    faces = [f for f in faces if not covered[list(f)].all()]
    obj = sl.make_mesh("Sheet", verts, faces, "BedSheet", "#dbe5f3")
    tk.uv_cm(obj)
    return obj


def mattress_object():
    """Seen between the slats and below the sheet: ticking cloth with a corded edge."""
    hx, hy, r = bed.MAT_HX - 0.4, bed.MAT_HY - 0.4, 5.0
    z0 = bed.MAT_Z0
    loops = [sl.rounded_rect(hx - 1.6, hy - 1.6, r - 1.6, z0, 160), sl.rounded_rect(hx - 0.5, hy - 0.5, r - 0.5, z0 + 0.35, 160),
             sl.rounded_rect(hx, hy, r, z0 + 1.2, 160), sl.rounded_rect(hx, hy, r, z0 + 8.0, 160)]
    verts, faces = sl.skin(loops, first_cap=True)
    body = sl.make_mesh("Ticking", verts, faces, "BedSheet", "#93a5bf")
    tk.uv_cm(sl.face_away(body, (0.0, 0.0, z0 + 6.0)))
    cord = sl.tube_object("Cord", sl.rounded_rect(hx + 0.1, hy + 0.1, r, z0 + 1.0, 180), 0.42, 6, "BedSheet", "#33466e", closed=True)
    return tk.join("Mattress", [body, cord])


def pillow_objects(pillows):
    made = []
    for k, (p, faces, uv, seam, color) in enumerate(pillows):
        body = sl.make_mesh(f"Case{k}", p, faces, "BedSheet", color)
        sl.set_uv(body, uv)
        line = sl.resample(p[seam], 170, closed=True)
        cord = sl.tube_object(f"Piping{k}", line, 0.3, 6, "BedSheet", "#33466e" if k == 0 else "#f4ead6", closed=True)
        made.append(tk.join(f"Pillow_{k}", [body, cord]))
    return made


def mat_objects():
    """Five vinyl-covered foam panels with piping, eyelets to let the air out, and carrying straps. Two bands of
    webbing run along the underside, which cars see from the floor."""
    parts = []
    half, r = bed.SLIDE_HALF, 0.85
    for k, (s0, s1, color) in enumerate(MAT_PANELS):
        s0, s1 = s0 + 0.2, s1 - 0.2
        loops = []
        stations = [(s0 + r * (1 - np.cos(a)), r * (1 - np.sin(a))) for a in np.linspace(0, 0.5 * np.pi, 4)]
        stations += [(s, 0.0) for s in np.linspace(s0 + r, s1 - r, 13)[1:-1]]
        stations += [(s1 - r * (1 - np.cos(a)), r * (1 - np.sin(a))) for a in np.linspace(0.5 * np.pi, 0, 4)]
        for s, inset in stations:
            # The middle of a panel is a little fuller than its seams.
            full = 0.16 * np.sin(np.pi * np.clip((s - s0) / (s1 - s0), 0, 1)) ** 0.6
            ring = sl.rounded_rect(half - inset, MAT_T / 2 - inset, max(r - inset, 0.05), 0.0, 44)
            t, w = ring[:, 0], ring[:, 1] - MAT_T / 2
            w = w + np.where(ring[:, 1] > 0, full * (1 - (np.abs(t) / half) ** 6), 0.0) - 0.1
            loops.append(np.stack([np.full(44, s), t, w], -1))
        verts, faces = sl.skin(np.array(loops), first_cap=True, last_cap=True)
        body = sl.make_mesh(f"Panel{k}", on_mat(verts), faces, "ColorLeather", color)
        tk.uv_cm(sl.recalc(body))
        parts.append(body)
        for w in (-0.12, 0.0 - MAT_T + 0.02):
            ring = sl.rounded_rect((s1 - s0) / 2 - 0.35, half - 0.12, 0.8, w, 76) + [(s0 + s1) / 2, 0.0, 0.0]
            parts.append(sl.tube_object(f"Pipe{k}", on_mat(ring), 0.2, 5, "ColorLeather", "#22262e", closed=True))
        for t in (-half * 0.52, half * 0.52):
            # Down to the floor the lowest panel lies on its bands, so they end where it touches.
            run = np.linspace(s0 + 1.2, s1 - (9.0 if k == len(MAT_PANELS) - 1 else 1.2), 12)
            band = np.stack([run, np.full(12, t), np.full(12, -MAT_T - 0.17)], -1)
            across = on_mat(band + [0.0, 1.0, 0.0]) - on_mat(band)
            parts.append(sl.ribbon_object("Webbing", on_mat(band), across, 3.4, 0.2, "Canvas", "#d8cdb4"))
            for side in (-1, 1):
                edge = np.stack([run, np.full(12, t + side * 1.25), np.full(12, -MAT_T - 0.29)], -1)
                parts.append(sl.ribbon_object("Stripe", on_mat(edge), across, 0.36, 0.06, "Canvas", "#c4472f"))
        if k:
            verts, faces = sl.skin(np.array([[(s0 - 1.4 + 2.4 * i / 3, t, w) for t, w in ((-half + 1.2, -0.55), (half - 1.2, -0.55), (half - 1.2, -0.95), (-half + 1.2, -0.95))] for i in range(4)]), True, True)
            hinge = sl.make_mesh(f"Hinge{k}", on_mat(verts), faces, "ColorLeather", "#22262e")
            tk.uv_cm(sl.recalc(hinge))
            parts.append(hinge)
        for side in (-1, 1):
            for s in (s0 + 9.0, s1 - 9.0) if k in (2, 3) else ():
                a = np.linspace(0, 2 * np.pi, 13)[:-1]
                ring = np.stack([s + 0.36 * np.cos(a), np.full(12, side * (half + 0.04)), -MAT_T / 2 + 0.36 * np.sin(a)], -1)
                parts.append(sl.tube_object("Eyelet", on_mat(ring), 0.13, 5, "Brass", closed=True))
            if k == 3:
                a = np.linspace(0, np.pi, 15)
                strap = np.stack([(s0 + s1) / 2 + 4.2 * np.cos(a), side * (half + 0.12 + 1.5 * np.sin(a) ** 0.7), np.full(15, -MAT_T / 2)], -1)
                parts.append(sl.ribbon_object("Strap", on_mat(strap), (0, 0, 1), 1.9, 0.22, "Canvas", "#22262e"))
    return [tk.join("Mat", parts)]


def height_map(objects, xs, ys, above=90.0):
    """What a car would stand on: the top of the visible model on a grid, NaN where there is nothing."""
    trees = []
    for obj in objects:
        verts = [Vector(v) for v in sl.vertices(obj)]
        trees.append(BVHTree.FromPolygons(verts, sl.face_indices(obj)))
    z = np.full((len(xs), len(ys)), np.nan)
    down = Vector((0.0, 0.0, -1.0))
    for i, x in enumerate(xs):
        for j, y in enumerate(ys):
            for tree in trees:
                hit = tree.ray_cast(Vector((x, y, above)), down)[0]
                if hit is not None and not z[i, j] > hit.z:
                    z[i, j] = hit.z
    return z


def smooth_map(z, rounds):
    """Blurs a height grid without touching its holes."""
    z = z.copy()
    for _ in range(rounds):
        solid = np.isfinite(z)
        total, weight = np.where(solid, z, 0.0) * 2.0, solid * 2.0
        for axis in (0, 1):
            for step in (-1, 1):
                moved, there = np.roll(np.where(solid, z, 0.0), step, axis), np.roll(solid, step, axis)
                edge = [slice(None), slice(None)]
                edge[axis] = 0 if step == 1 else -1
                there[tuple(edge)] = False
                total, weight = total + moved * there, weight + there
        z = np.where(solid, total / np.maximum(weight, 1e-9), np.nan)
    return z


def solids(objects):
    """The drivable top measured from the model, plus blocks below it so nothing falls or shoots through."""
    step = 2.0
    xs, ys = np.arange(-49.5, 166.0, step), np.arange(-160.0, 98.6, step)
    seen = height_map(objects, xs, ys)
    z = smooth_map(seen, 2)
    # Hems stand a little proud of the sheet; wheels roll over them instead of hitting a kerb.
    gx, gy = np.meshgrid(xs, ys, indexing="ij")
    verts = np.stack([gx, gy, np.nan_to_num(z)], -1).reshape(-1, 3)
    faces = sl.grid_faces(len(xs), len(ys))
    faces = faces[np.isfinite(z.reshape(-1))[faces].all(axis=1)]
    used = np.unique(faces)
    renumber = np.zeros(len(verts), int)
    renumber[used] = np.arange(len(used))
    sl.solid("Bed", verts[used], renumber[faces], "Fabric", True, "top")
    gy_, gx_ = np.gradient(z, step)
    slope = np.degrees(np.arctan(np.nan_to_num(np.hypot(gx_, gy_), nan=1e3)))
    top = np.isfinite(z) & (z > 44.0) & (gx < 46.0) & (gy < 58.0)
    ramp = np.isfinite(z) & bed.on_slide(gx, gy, 13.0) & (gx > 56.0)
    lane = top & (np.abs(gx - bed.valley_line(gy)) < 9.0)
    for name, where in (("bed top", top), ("valley", lane), ("slide", ramp)):
        off = np.abs(z - seen)[where]
        print(f"  {name}: slope mean {slope[where].mean():.0f}, 95% below {np.percentile(slope[where], 95):.0f}, worst {slope[where].max():.0f} degrees; "
              f"solid off by {off.mean():.2f} mean, {np.percentile(off, 95):.2f} at 95%")
    block = lambda name, lo, hi: sl.solid(name, [(x, y, w) for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for w in (lo[2], hi[2])], None, "Fabric", False, name)
    block("mattress", (-bed.MAT_HX, -bed.MAT_HY, bed.MAT_Z0), (bed.MAT_HX, bed.MAT_HY, bed.MAT_Z1 - 0.5))
    for s0, s1 in ((16.0, 44.0), (44.0, 80.0), (80.0, 116.0)):
        slab = [(s, t, w) for s in (s0, s1) for t in (-17.0, 17.0) for w in (-MAT_T, -0.6)]
        sl.solid("mat", on_mat(slab), None, "Rubber", False, "mat")
    return seen, z


def main():
    sl.start()
    cache = os.path.join(tk.ROOT, "captures", "bedding_sim.npz")
    if OPT.get("reuse") and os.path.exists(cache):
        data = np.load(cache, allow_pickle=True)
        middle, flat, pillows = data["middle"], data["flat"], [tuple(p) for p in data["pillows"]]
    else:
        pillows = make_pillows()
        middle, flat = simulate_quilt(pillows)
        packed = np.empty(len(pillows), object)
        packed[:] = pillows
        np.savez(cache, middle=middle, flat=flat, pillows=packed)
    visible = [quilt_object(middle, flat), sheet_object(), mattress_object()] + pillow_objects(pillows) + mat_objects()
    solids([o for o in visible if not o.name.startswith("Mattress")])
    sl.report(visible, "bedding")
    for obj in visible:
        tk.shade(obj, 80)
    tk.export("soft/bedding")
    if tk.wants_preview():
        sl.preview_print()
        tag = str(OPT.get("out", "bedding"))
        sl.shoot(tag + "_air", (235, -270, 190), (35, -35, 35), 38)
        sl.shoot(tag + "_valley", (4, -94, 60.5), (0, 60, 52), 55)
        sl.shoot(tag + "_slide", (190, -190, 14), (60, -50, 36), 40)
        sl.shoot(tag + "_below", (150, -60, 5), (80, -80, 26), 60)
        sl.shoot(tag + "_head", (120, 10, 85), (0, 72, 48), 40)


if __name__ == "__main__":
    main()
