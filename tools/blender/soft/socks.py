# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Socks under the bed.

* `sock_tunnel`: half inside out, its mouth propped open: a cave for a buggy, open towards -Y (+Z in game).
* `sock_crumpled`: dropped where it was taken off.
* `sock_ball`: a pair rolled into a ball, light enough to be pushed around.

`tools/game model soft/socks --preview [-- name name]`
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import clothsim as cs  # noqa: E402
import softlib as sl  # noqa: E402

tk = sl.tk


def tube_grid(rings, around):
    """Faces of an open tube of `rings` x `around` points (counter-clockwise seen along -axis)."""
    return sl.grid_faces(rings, around, wrap_v=True)


def smooth_tube(points, rings, around, factor=2):
    """Twice as many points in both directions, with smooth curves through the simulated ones."""
    grid = np.asarray(points, float).reshape(rings, around, 3)
    wrapped = np.concatenate([grid[:, -3:], grid, grid[:, :4]], axis=1)
    n = wrapped.shape[1]
    fine = sl.refine(wrapped, (rings - 1) * factor + 1, (n - 1) * factor + 1)
    return fine[:, 3 * factor:3 * factor + around * factor]


def sock_mesh(name, grid, girth, length, thick, band, ribs=0, rib_rows=0.0, rib=0.07, outward=None):
    """A knitted tube with a body. `band(v)` gives the colour index for every ring position in cm."""
    rings, around = grid.shape[:2]
    faces = tube_grid(rings, around)
    verts = grid.reshape(-1, 3)
    normals = sl.vertex_normals(verts, faces)
    if outward is not None and (normals * outward(verts)).sum() < 0:
        faces, normals = faces[:, ::-1], -normals
    v = np.linspace(0, length, rings)
    if ribs:
        wave = 0.5 + 0.5 * np.cos(np.arange(around) / around * 2 * np.pi * ribs)
        share = sl.smoothstep(rib_rows, rib_rows - 0.4, v)
        above = sl.smoothstep(0.05, 0.6, verts[:, 2])  # no ribs where it is pressed on the floor
        verts = verts + normals * (rib * (wave[None] * share[:, None]).reshape(-1) * above)[:, None]
    both, every, front = sl.thicken(verts, faces, 0.0, thick)
    ring_of_face = (every % front)[:, 0] // around
    kinds, colors = band
    slots = np.array([kinds(x) for x in v])[np.minimum(ring_of_face, rings - 1)]
    obj = sl.make_mesh(name, both, every, face_slots=([("Knit", c) for c in colors], slots))
    # The seam of the UV map runs along one line; the texture repeats there without a jump.
    uv = np.stack([np.tile(np.arange(around) / around * girth, rings), np.repeat(v, around)], -1)
    sl.set_uv(obj, np.vstack([uv, uv]))
    layer = obj.data.uv_layers.active
    loops = np.empty(len(obj.data.loops) * 2, np.float32)
    layer.data.foreach_get("uv", loops)
    loops = loops.reshape(-1, 2)
    starts = np.array([p.loop_start for p in obj.data.polygons])
    sizes = np.array([p.loop_total for p in obj.data.polygons])
    for k in np.nonzero(sizes == 4)[0]:
        part = loops[starts[k]:starts[k] + 4]
        if np.ptp(part[:, 0]) > girth / 2:
            part[part[:, 0] < girth / 2, 0] += girth
    layer.data.foreach_set("uv", loops.ravel())
    return obj


def views(name, parts, shots):
    obj = tk.join("Sock", parts)
    sl.report([obj], name)
    tk.shade(obj, 70)
    tk.export("soft/" + name)
    if tk.wants_preview():
        for k, (eye, target, fov) in enumerate(shots):
            sl.shoot(f"{name}_{k}", eye, target, fov)


ORANGE, CREAM, TEAL, PALE = "#d8693a", "#efe4cc", "#2f7f86", "#e6a184"


def slouch(y, angle, rng, spots, reach=(0.25, 0.5), width=(0.45, 0.8)):
    """Soft folds across a tube, like knitting that has slid down: each one runs around a part of it, is
    fuller on one side and leans over its neighbour. Returns (outwards, along) in cm for grids of `y` (cm) and
    `angle`."""
    out, along = np.zeros_like(y), np.zeros_like(y)
    for at in spots:
        middle, spread = rng.uniform(0.15, 0.85) * np.pi, rng.uniform(0.55, 1.25)
        line = at + 0.55 * np.sin(angle * rng.uniform(1.0, 2.2) + rng.uniform(0, 6)) + rng.uniform(-0.9, 0.9) * (angle - middle) / np.pi
        turn = np.abs((angle - middle + np.pi) % (2 * np.pi) - np.pi)
        here = sl.smoothstep(spread + 0.9, spread * 0.35, turn)
        w, tall = rng.uniform(*width), rng.uniform(*reach)
        d = (y - line) / w
        ridge = np.exp(-(d**2)) - 0.55 * np.exp(-(((d + 1.35) / 0.8) ** 2))
        out += tall * here * ridge
        along -= 0.7 * tall * here * np.exp(-((d - 0.1) ** 2))
    return out, along


def sock_tunnel():
    sl.start()
    rng = np.random.default_rng(4)
    girth, length = 25.0, 34.0
    around, rings = 56, 88
    a = np.arange(around) / around * 2 * np.pi
    y = np.linspace(-13.4, 13.0, rings)
    # Propped open at the mouth, a heel in the middle, the foot lies flat.
    toe = np.sqrt(np.clip(1 - np.clip((y - 9.6) / 3.4, 0, 1) ** 2, 0.0, 1))
    marks = [-13.4, -10.0, -5.0, -1.0, 2.0, 4.6, 7.0, 10.0, 13.0]
    height = sl.refine(np.array([5.9, 5.55, 5.1, 4.75, 4.6, 3.6, 2.2, 1.75, 1.6])[:, None].repeat(2, 1), 9, 2)[:, 0]
    height = np.interp(y, marks, height)
    height = np.convolve(np.pad(height, 5, mode="edge"), np.ones(11) / 11, mode="valid") * (0.12 + 0.88 * toe)
    width = np.interp(y, marks, [5.0, 4.75, 4.6, 4.75, 5.2, 5.1, 4.8, 4.5, 4.2])
    width = np.convolve(np.pad(width, 5, mode="edge"), np.ones(11) / 11, mode="valid") * (0.05 + 0.95 * toe)
    bend = 0.030 * np.maximum(y + 1.0, 0.0) ** 2
    c, s_ = np.cos(a), np.sin(a)
    # The foot is tipped over: its top slides to one side.
    lean = np.interp(y, [-4.0, 5.0, 12.0], [0.0, 0.45, 0.8])
    top = np.maximum(s_, 0.0) ** 0.82
    under = np.maximum(-s_, 0.0) ** 1.4
    grid = np.stack([
        bend[:, None] + width[:, None] * np.sign(c) * np.abs(c) ** 0.86 + lean[:, None] * top,
        np.repeat(y[:, None], around, 1),
        0.42 + (height[:, None] - 0.42) * top - 0.30 * under,
    ], -1)
    faces = tube_grid(rings, around)
    outward = lambda q: q - np.array([0.0, 0.0, 1.0]) - q * [0, 1, 0]
    n = sl.vertex_normals(grid.reshape(-1, 3), faces)
    if (n * outward(grid.reshape(-1, 3))).sum() < 0:
        n = -n
    n = n.reshape(grid.shape)
    spots = [-9.4, -7.9, -6.3, -4.6, -3.2, -1.7, -0.4, 0.9, 2.3, 3.6, 4.6, 5.7, 6.9, 8.3, 9.6]
    out, along = slouch(np.repeat(y[:, None], around, 1), np.repeat(a[None], rings, 0), rng, spots)
    free = sl.smoothstep(-0.25, 0.25, s_)[None] * sl.smoothstep(-12.6, -10.0, y)[:, None] * (0.25 + 0.75 * toe)[:, None]
    soft = 0.16 * sl.fbm(grid / [2.4, 1.5, 2.4], 3, seed=7)
    grid = grid + n * ((out + soft) * free)[..., None]
    grid[..., 1] += along * free
    grid[..., 2] = np.maximum(grid[..., 2], 0.3)
    colors = (lambda v: 1 if 9.0 < v < 10.8 or 12.3 < v < 14.1 else (2 if v > 29.0 or 18.5 < v < 21.5 else 0)), [ORANGE, CREAM, TEAL]
    body = sock_mesh("Tube", grid, girth, length, 0.2, colors, outward=outward)
    # The cuff, turned inside out over the tube: the pale reverse of the knitting, with ribs.
    use = np.linspace(0, 12, 12).astype(int)
    lift = np.concatenate([[0.02, 0.3, 0.44], np.full(9, 0.46)])
    lift[-1] = 0.34
    cuff = grid[use] + n[use] * lift[:, None, None]
    cuff[1, :, 1] = y[0] - 0.24
    cuff[2, :, 1] = y[0] - 0.02
    cuff[..., 2] = np.where(s_ < -0.12, 0.03, np.maximum(cuff[..., 2], 0.2))  # under the sock it is pressed flat
    cuff = sl.refine(np.concatenate([cuff, cuff[:, :1]], 1), 13, 129)[:, :-1]
    cuff_obj = sock_mesh("Cuff", cuff, girth, 5.0, 0.16, ((lambda v: 0), [PALE]), ribs=32, rib_rows=9.0, rib=0.16, outward=outward)
    parts = [body, cuff_obj]
    for o in parts:
        v = sl.vertices(o)
        v[:, 2] = np.maximum(v[:, 2], 0.02)
        sl.set_vertices(o, v)
    sl.copy_solid([body], "Fabric", 1300, "skin")
    views("sock_tunnel", parts, [((20, -30, 11), (1, -1, 2.0), 34), ((2, -32, 4.0), (0, 0, 2.6), 26), ((-24, 22, 13), (1, 1, 1.5), 34)])


def sock_crumpled():
    sl.start()
    girth, length = 19.0, 34.0
    around, rings = 28, 50
    a = np.arange(around) / around * 2 * np.pi
    s = np.linspace(0, 1, rings)
    # Standing in the air like a chimney that starts to collapse; gravity does the rest.
    r = girth / (2 * np.pi)
    taper = np.interp(s, [0, 0.45, 0.55, 0.65, 0.9, 1.0], [1.0, 0.95, 1.1, 0.92, 0.9, 0.25])
    rest = np.stack([r * taper[:, None] * np.cos(a), r * taper[:, None] * np.sin(a), np.repeat(s[:, None] * length, around, 1)], -1)
    sway = np.stack([2.4 * np.sin(s * 6.0 + 0.6), 3.4 * np.sin(s * 4.4 + 2.0) + 4.0 * s, 0 * s], -1)
    start = rest * [1.1, 0.7, 0.6] + sway[:, None]
    start = start + 0.3 * sl.fbm(rest / [3.5, 3.5, 2.6], 2, seed=9)[..., None] * np.array([1.0, 1.0, 0.0])
    start[..., 2] = start[..., 2].max() - start[..., 2] + 0.4
    sim = cs.ClothSim(0.02)
    sim.floor(0.0, gap=0.12, friction=14.0)
    cloth = sim.cloth(
        "Sock", start.reshape(-1, 3), tube_grid(rings, around), rest=rest.reshape(-1, 3), thickness=0.3, self_collision=True, self_thickness=0.42,
        quality=6, collision_quality=2, mass=0.6, tension=14.0, compression=10.0, shear=4.0, bending=2.5, friction=10.0, air=2.0, self_friction=8.0,
    )
    sim.run(75)
    p = sim.positions(cloth)
    sim.close()
    grid = smooth_tube(p, rings, around, 2)
    colors = (lambda v: 1 if (6.5 < v < 7.7 or 8.7 < v < 9.9) else (2 if v > 30.0 or 15.0 < v < 19.0 else 0)), ["#e8e0cd", "#c8433c", "#7e8794"]
    body = sock_mesh("Tube", grid, girth, length, 0.2, colors, ribs=28, rib_rows=6.0, rib=0.1)
    v = sl.vertices(body)
    v[:, 2] = np.maximum(v[:, 2], 0.02)
    sl.set_vertices(body, v)
    sl.centre(body)
    sl.top_solid([body], "Fabric", 0.7, 1)
    views("sock_crumpled", [body], [((16, -18, 9), (0, 0, 1.6), 34), ((-20, -6, 4.0), (0, 0, 1.6), 32)])


def sock_ball():
    sl.start()
    blue, light, mustard = "#3f5f97", "#d8dce6", "#e2a93b"
    # Outside: one cuff pulled over the whole bundle, with a mouth towards +Y.
    around, rings = 96, 42
    a = np.arange(around) / around * 2 * np.pi
    t = np.linspace(0.0, 1.0, rings)
    angle = np.pi * (1.0 - 0.80 * t)  # from the closed end (-Y) to the mouth
    size = np.array([3.45, 4.1, 2.95])
    ring = np.stack([np.sin(angle)[:, None] * np.cos(a), np.repeat(np.cos(angle)[:, None], around, 1), np.sin(angle)[:, None] * np.sin(a)], -1)
    grid = ring * size
    normal = ring / size
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    # Folds run towards the mouth, where the cuff is gathered.
    folds = sl.ridged(np.stack([np.cos(a)[None].repeat(rings, 0) * 1.7, np.sin(a)[None].repeat(rings, 0) * 1.7, np.repeat(t[:, None] * 1.3, around, 1)], -1), 2, seed=3)
    lumps = sl.fbm(ring * 1.6, 3, seed=6)
    ribs = (0.5 + 0.5 * np.cos(a * 32)) * sl.smoothstep(0.62, 0.7, t)[:, None]
    grid = grid + normal * (0.42 * (folds - 0.45) + 0.34 * lumps + 0.09 * ribs)[..., None]
    grid[..., 1] += (0.35 * np.sin(a * 2 + 0.7) + 0.25 * np.sin(a * 3 + 2.0)) * sl.smoothstep(0.7, 1.0, t)[:, None]
    grid[0] = grid[0].mean(axis=0) + 0.02 * ring[1]
    outward = lambda q: q
    bands = (lambda v: 1 if 17.0 < v < 18.2 or 19.0 < v < 20.2 else 0), [blue, light]
    shell = sock_mesh("Outer", grid, 21.0, 24.0, 0.24, bands, outward=outward)
    # Inside: the rolled up rest, folded layers that show in the mouth.
    m = 48
    layers = []
    for k, (radius, reach, color) in enumerate(((2.35, 4.05, blue), (1.75, 4.45, light), (1.15, 4.75, mustard))):
        b = np.arange(m) / m * 2 * np.pi
        wobble = 1.0 + 0.10 * np.sin(b * 2 + k * 1.9) + 0.06 * np.sin(b * 5 + k)
        flat = np.array([1.12, 0.78])
        path = [(1.0, -1.2), (1.0, 0.0), (0.93, 0.16), (0.8, 0.1), (0.72, -0.4), (0.66, -1.6)]
        loops = []
        for scale, back in path:
            ring_ = np.stack([radius * scale * wobble * np.cos(b) * flat[0], np.full(m, reach + back) + 0.22 * np.sin(b * 3 + k), radius * scale * wobble * np.sin(b) * flat[1]], -1)
            loops.append(ring_ + [0.12 * k, 0.0, 0.1 * k])
        verts, faces = sl.skin(np.array(loops))
        roll = sl.make_mesh("Layer", verts, faces, "Knit", color)
        sl.set_uv(roll, np.stack([np.tile(b * radius, len(path)), np.repeat(np.arange(len(path)) * 0.5, m)], -1))
        layers.append(sl.recalc(roll))
    plug = tk.box("Plug", (4.4, 5.0, 3.4), (0.1, 1.0, 0.1), "Knit", blue, bevel=1.2)
    tk.uv_cm(plug)
    obj = tk.join("Sock", [shell, plug, *layers])
    sl.rest_on_floor(obj, down=(0.1, 0.05, -1.0), least_area=0.1)
    sl.centre(obj)
    sl.hull_of(obj, "Fabric", "ball")
    views("sock_ball", [obj], [((9, 15, 7), (0, 0, 2.8), 34), ((-14, -10, 6), (0, 0, 2.8), 34)])


ITEMS = {f.__name__: f for f in (sock_tunnel, sock_crumpled, sock_ball)}


def main():
    wanted = [a for a in sys.argv if a in ITEMS]
    for name in wanted or ITEMS:
        ITEMS[name]()


if __name__ == "__main__":
    main()
