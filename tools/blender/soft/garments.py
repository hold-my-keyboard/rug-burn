# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Clothes on hangers for the closet. They hang in the way like curtains, the hem touches the floor.

The origin is where the hook sits on the rod. The front of the clothes faces -Y (+Z in the game), so the rod runs
along Y, from front to back, as in every closet. Each one comes in two falls of the cloth: `_0` hangs still, `_1`
was just pushed. The game swings them forwards and backwards, around X.

`tools/game model soft/garments --preview [-- name name]`
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import clothsim as cs  # noqa: E402
import sewing  # noqa: E402
import softlib as sl  # noqa: E402

tk = sl.tk

SHOULDER = -7.5  # height of the neck point of all coats, under the rail


def hanger_line(width, drop):
    x = np.linspace(-width, width, 41)
    return np.stack([x, 0.4 * (np.abs(x) / width) ** 2, SHOULDER - 1.2 - drop * (np.abs(x) / width) ** 1.35], -1)


class Coat:
    """Flat pattern and simulation of anything with two sleeves. All sizes in centimetres."""

    def __init__(self, length, neck=7.0, tip=17.0, slope=4.2, armhole=19.0, chest=20.0, hem=24.0, waist=None, sleeve=50.0, cuff=6.5, neck_front=6.0,
                 neck_back=1.5, columns=24, rows=30, along=17):
        self.length, self.neck, self.tip = length, neck, tip
        self.pattern = sewing.Pattern()
        self.rows_a = 7
        hole = self.rows_a
        u = np.linspace(-1, 1, columns + 1)
        near = int(np.argmin(np.abs(u - neck / tip)))
        u = np.interp(np.arange(columns + 1), [0, columns - near, columns / 2, near, columns], [-1, -neck / tip, 0, neck / tip, 1])
        self.neck_columns = (columns - near, near)
        t_hole = np.linspace(0, 1, hole + 1)
        t_low = np.linspace(0, 1, rows - hole + 1)[1:]
        side_x = np.concatenate([tip + (chest - tip) * t_hole ** 1.6, chest + (hem - chest) * t_low])
        if waist:
            at, narrow, reach = waist
            z = -slope - armhole - (length - slope - armhole) * t_low
            side_x[hole + 1:] -= narrow * np.exp(-(((z + at) / reach) ** 2))
        level = np.concatenate([-slope - armhole * t_hole, -slope - armhole - (length - slope - armhole) * t_low])
        self.columns, self.rows = columns, rows
        self.ids = {}
        for face, turned, depth in (("front", False, neck_front), ("back", True, neck_back)):
            top = np.where(np.abs(u) <= neck / tip + 1e-6, -depth * np.sqrt(np.clip(1 - (u * tip / neck) ** 2, 0, 1)), -slope * (np.abs(u) * tip - neck) / (tip - neck))
            z = np.where(np.arange(rows + 1)[:, None] <= hole, top + (level[hole] - top) * (np.arange(rows + 1)[:, None] / hole), level[:, None])
            z[:hole + 1, 0], z[:hole + 1, -1] = level[:hole + 1], level[:hole + 1]
            x = side_x[:, None] * u
            flat = np.stack([x, 0 * x, z], -1)
            sign = -1.0 if face == "front" else 1.0
            round_ = np.sqrt(np.clip(1 - u**2, 0, 1)) * sl.smoothstep(0.0, 0.25, -z / length)
            start = flat.copy()
            start[..., 0] *= 1 - 0.27 * sl.smoothstep(-slope - 0.5 * armhole, -length, z)
            start[..., 1] = sign * (0.4 + 3.6 * round_)
            self.ids[face] = (flat, start, turned)
        self.sleeves = (sleeve, cuff, along, hole)
        self.side_x, self.level = side_x, level

    def sew(self, sway, seed, sleeve_drop=(24.0, 24.0)):
        """Adds the patches and seams. `sway` pushes the lower part forwards or back."""
        p = self.pattern
        sleeve, cuff, along, hole = self.sleeves
        ids = {}
        for face, (flat, start, turned) in self.ids.items():
            t = sl.smoothstep(-25.0, -self.length, flat[..., 2])
            # Folds that begin under the chest and get deeper towards the hem.
            wave = sl.fbm(np.stack([flat[..., 0] / 4.6, flat[..., 2] / 75.0, 0 * t + seed], -1), 2, seed=seed)
            start = start.copy()
            start[..., 1] += (0.15 + 0.85 * t) * 6.5 * wave + t * sway
            ids[face] = p.add(face, flat, start, turned)
        k = np.arange(hole + 1)
        for side in (-1, 1):
            edge = np.stack([side * self.side_x[: hole + 1], self.level[: hole + 1]], -1)
            angle = np.radians(54.0)
            way = np.array([side * np.cos(angle), -np.sin(angle)])
            across = np.array([-side * np.sin(angle), -np.cos(angle)])
            end = edge[0] + way * sleeve
            cuff_line = end + across * (2 * cuff) * (k / hole)[:, None]
            s = np.linspace(0, 1, along + 1)
            flat2 = edge[:, None] * (1 - s[None, :, None]) + cuff_line[:, None] * s[None, :, None]
            flat = np.stack([flat2[..., 0], 0 * flat2[..., 0], flat2[..., 1]], -1)
            for face, sign in (("front", -1.0), ("back", 1.0)):
                drop = np.radians(sleeve_drop[(side + 1) // 2]) * sl.smoothstep(0.0, 0.35, s)
                rel = flat2 - edge[0]
                c, w = np.cos(drop * side), np.sin(drop * side)
                turned2 = np.stack([rel[..., 0] * c + rel[..., 1] * w, -rel[..., 0] * w + rel[..., 1] * c], -1) + edge[0]
                bulge = np.sin(np.pi * np.clip(k / hole, 0, 1))[:, None]
                start = np.stack([turned2[..., 0], sign * (0.35 + 3.0 * bulge * (1 + 0 * s)), turned2[..., 1]], -1)
                start[..., 1] += sl.smoothstep(0.2, 1.0, s) * sway * 0.6
                name = f"{face}{'R' if side > 0 else 'L'}"
                turned = (face == "back") != (side < 0)
                ids[name] = p.add(name, flat, start, turned)
        c0, c1 = self.neck_columns
        p.sew(ids["front"][0, :c0 + 1], ids["back"][0, :c0 + 1])
        p.sew(ids["front"][0, c1:], ids["back"][0, c1:])
        for column, tag in ((0, "L"), (-1, "R")):
            p.sew(ids["front"][hole:, column], ids["back"][hole:, column])
            for face in ("front", "back"):
                p.sew(ids[face][: hole + 1, column], ids[face + tag][:, 0])
            p.sew(ids["front" + tag][0], ids["back" + tag][0])
            p.sew(ids["front" + tag][-1], ids["back" + tag][-1])
        self.named = ids

    def hang(self, frames=60, pressure=0.6, bending=1.2, mass=0.35, tension=18.0, friction=3.0):
        start, rest, faces = self.pattern.build()
        start = start + [0, 0, SHOULDER]
        pins = np.zeros(len(start))
        c0, c1 = self.neck_columns
        row = self.named["front"][0]
        pins[self.pattern.pick(row[1:c0 + 1])] = 1.0
        pins[self.pattern.pick(row[c1:-1])] = 1.0
        back = self.named["back"][0]
        pins[self.pattern.pick(back[c0:c1 + 1])] = 0.8
        sim = cs.ClothSim(0.02)
        body = sim.cloth(
            "Coat", start, faces, rest=rest, pins=pins, thickness=0.4, self_collision=False, quality=6, mass=mass, tension=tension, compression=tension * 0.8, shear=5.0,
            bending=bending, air=3.0, pressure=pressure, friction=friction,
        )
        sim.run(frames)
        p = sim.positions(body)
        sim.close()
        return p

    def over_hanger(self, p, width, drop, room=1.75):
        """The simulation knows no hanger, so front and back are parted around it afterwards: `room` to both sides
        of the bar, and the seam on the shoulders rests on top of it."""
        p, line = p.copy(), hanger_line(width, drop)
        side = {face: np.unique(np.concatenate([self.pattern.pick(self.named[face + arm].ravel()) for arm in ("", "L", "R")])) for face in ("front", "back")}
        seam = np.intersect1d(side["front"], side["back"])
        for face, sign in (("front", -1.0), ("back", 1.0)):
            k = np.setdiff1d(side[face], seam)
            x, over = p[k, 0], p[k, 2] - np.interp(p[k, 0], line[:, 0], line[:, 2])
            need = room * sl.smoothstep(-8.0, -2.0, over) * sl.smoothstep(2.2, 1.0, over) * sl.smoothstep(width + 3.0, width, np.abs(x))
            middle = np.interp(x, line[:, 0], line[:, 1])
            p[k, 1] = np.where(need > 0.0, middle + sign * np.maximum(sign * (p[k, 1] - middle), need), p[k, 1])
        rest = np.interp(p[seam, 0], line[:, 0], line[:, 2]) + 1.25
        on_top = seam[(np.abs(p[seam, 0]) < width + 0.5) & (np.abs(p[seam, 2] - rest) < 1.5)]
        p[on_top, 2] = np.maximum(p[on_top, 2], np.interp(p[on_top, 0], line[:, 0], line[:, 2]) + 1.25)
        return p


def hanger(width, drop, slot="WalnutDark", color=None, hook="BrushedSteel"):
    """A wooden hanger with a hook over the rod. Its shoulders reach `width` to both sides."""
    top = SHOULDER - 0.9
    parts = [sl.tube_object("Hanger", hanger_line(width, drop), lambda t: 0.62 - 0.17 * abs(2 * t - 1) ** 2, 12, slot, color, flat=0.25)]
    a = np.linspace(np.pi * 0.95, -np.pi * 0.18, 16)
    curl = np.stack([1.55 * np.cos(a), 0 * a, 1.55 * np.sin(a)], -1)
    neck = np.array([[-1.55, 0, -1.2], [-1.1, 0, -2.6], [-0.2, 0, -3.8], [0, 0, top + 0.2]])
    line = np.vstack([curl[::-1], neck])
    parts.append(sl.tube_object("Hook", sl.spline(line, 44), 0.17, 8, hook))
    parts.append(tk.cylinder("Collar", 0.42, 0.5, (0, 0, top + 0.45), slot="Brass", sides=16, bevel=0.08))
    tk.uv_cm(parts[-1])
    return parts


def hood(cloth, color, slot, size=1.0):
    """A hood that fell back: a sack with its mouth behind the neck. It hangs from both shoulders, so its folds
    are swags. The rolled edge of the mouth runs around the neck and meets in front. `cloth` are the points of the
    coat, on whose back it lies."""
    around, long, top = 56, 21.0 * size, SHOULDER + 1.2
    v = np.linspace(0, 1, 36)
    end = np.sqrt(1 - np.clip((v - 0.40) / 0.60, 0, 1) ** 2.4)
    half = (8.9 + 3.6 * np.sin(np.pi * np.clip(v / 0.85, 0, 1)) ** 1.2) * size * end
    deep = (1.7 + 4.6 * np.sin(np.pi * v ** 0.72) ** 0.8) * end
    a = np.linspace(0, 2 * np.pi, around, endpoint=False)
    outer, u = np.maximum(np.sin(a), 0.0), np.cos(a)
    loops = []
    for k, t in enumerate(v):
        z = top - long * t
        behind = cloth[(np.abs(cloth[:, 0]) < 9.0) & (cloth[:, 1] > 0.0) & (np.abs(cloth[:, 2] - z) < 2.0)]
        rest = max(np.percentile(behind[:, 1], 70) if len(behind) else 0.0, 2.4) - 0.3
        fold = np.sin(2 * np.pi * (3.1 * t - 0.62 * (1 - u**2)) + 1.1 * u)
        swag = 1.05 * np.sin(np.pi * t) ** 0.6 * (0.25 + 0.75 * (1 - u**2)) * fold
        y = rest + outer**0.7 * deep[k] + outer * swag
        # The middle of the mouth sinks, the weight of the tip pulls it down.
        loops.append(np.stack([half[k] * u, y, z - outer * (1 - u**2) * (1.6 * (1 - t) ** 2 - 0.8 * swag)], -1))
    loops = np.array(loops)
    loops += (0.35 * sl.fbm(loops / [3.6, 3.6, 5.0], 3, seed=11))[..., None] * [0.4, 1.0, 0.4]
    verts, faces = sl.skin(loops, False, True)
    sack = sl.recalc(sl.make_mesh("Hood", verts, faces, slot, color))
    tk.uv_cm(sack)
    middle = loops[1:, around // 4]
    seam = sl.tube_object("HoodSeam", middle + [0.0, 0.05, 0.0], 0.2, 6, slot, color)
    b = np.linspace(-0.5 * np.pi + 0.12, 1.5 * np.pi - 0.12, 60)
    front = np.maximum(-np.sin(b), 0.0)
    ring = np.stack([8.4 * np.cos(b), -0.6 + np.where(np.sin(b) > 0, 5.4, 4.2) * np.sin(b), SHOULDER + 1.0 - 5.6 * front**1.3], -1)
    edge = sl.tube_object("HoodEdge", ring, lambda t: 0.75 + 0.95 * np.sin(np.pi * t) ** 0.7, 14, slot, color, flat=0.3)
    edge = sl.displace(edge, lambda v, m: v + m * (0.35 * sl.fbm(v / 3.0, 2, seed=3))[:, None])
    return [sack, seam, edge]


def ring_band(name, sheets, reach, slot, color, thick, ribs, start=0.0, inside=False):
    """A band of cloth over the open end of two patches sewn together (hem of the body or end of a sleeve). It
    starts `start` cm above the edge and is about `reach` cm high. It uses the very points of the cloth below,
    so it follows every fold. `inside` closes it with an inner side, for bands that replace the cloth."""
    rows, normals = [], []
    for k, (sheet, kind) in enumerate(sheets):
        g, n = (np.swapaxes(sheet.grid, 0, 1), np.swapaxes(sheet.n, 0, 1)) if kind == "sleeve" else (sheet.grid, sheet.n)
        step = np.linalg.norm(np.diff(g, axis=0), axis=2).mean()
        last = len(g) - 1 - int(round(start / step))
        first = max(0, last - max(1, int(round(reach / step))))
        g, n = g[last:first - 1 if first else None:-1], n[last:first - 1 if first else None:-1]
        rows.append(g[:, :-1] if k == 0 else g[:, :0:-1])
        normals.append(n[:, :-1] if k == 0 else n[:, :0:-1])
    lines, n = np.concatenate(rows, axis=1), np.concatenate(normals, axis=1)
    n = n / np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-9)
    wave = 0.0
    if ribs:
        fine = lambda f: np.stack([sl.resample(l, ribs * 4, closed=True) for l in f])
        lines, n = fine(lines), fine(n)
        wave = 0.16 * np.tile([0.0, 1.0, 1.0, 0.0], ribs)[None, :, None]
    loops = np.concatenate([lines[:1] - n[:1] * (0.35 if start == 0.0 else 0.02), lines + n * (thick + wave), lines[-1:] - n[-1:] * 0.02])
    if inside:
        loops = np.concatenate([loops, lines[::-1] - n[::-1] * 0.1])
    verts, faces = sl.skin(loops, wrap=inside)
    obj = sl.make_mesh(name, verts, faces, slot, color)
    obj = sl.recalc(obj) if inside else sl.face_away(obj, lines[0].mean(axis=0))
    m = loops.shape[1]
    girth = np.linalg.norm(np.diff(lines[0], axis=0), axis=1).sum()
    v = np.concatenate([[-0.4], np.linspace(0, reach, len(lines)), [reach + 0.2]])
    v = np.concatenate([v, v[-2:0:-1]]) if inside else v
    return sl.set_uv(obj, np.stack([np.tile(np.linspace(0, girth, m), len(loops)), np.repeat(v, m)], -1))


def sheets_of(fine, flats):
    """The simulated patches, ready for things to be sewn on."""
    front, back = np.array([0.0, -1.0, 0.0]), np.array([0.0, 1.0, 0.0])
    return {name: sewing.Sheet(grid, flats[name], front if name.startswith("front") else back) for name, grid in fine.items()}


def finish(name, parts, height, shots=None):
    obj = tk.join("Garment", parts)
    sl.report([obj], name)
    tk.shade(obj, 60)
    tk.export("soft/" + name)
    if tk.wants_preview():
        # Stand it on the preview floor, like in the closet.
        obj.location.z = height
        for k, (eye, target, fov) in enumerate(shots or [((60, -150, 52), (0, 0, height * 0.52), 42), ((-22, -62, 9), (0, 0, 22), 44)]):
            sl.shoot(f"{name}_{k}", eye, target, fov)


FALL = [dict(sway=0.0, seed=3, sleeve_drop=(31.0, 30.0)), dict(sway=7.0, seed=8, sleeve_drop=(26.0, 33.0))]


def raincoat(state):
    yellow, navy, silver = "#ecb526", "#27405c", "#dfe5ea"
    sl.start()
    coat = Coat(length=91.5, neck=7.5, chest=20.5, hem=29.0, sleeve=52.0, cuff=7.2)
    coat.sew(**FALL[state])
    p = coat.over_hanger(coat.hang(frames=45, pressure=0.12, bending=1.6), 16.5, 4.0)
    shell, fine, flats = sewing.garment("Coat", coat.pattern, p, 2, 0.16, "Nylon", yellow, ("Canvas", navy), lambda v: 0.10 * sl.fbm(v / 2.2, 2, seed=5))
    s = sheets_of(fine, flats)
    front, back = s["front"], s["back"]
    parts = [shell, *hanger(16.5, 4.0), *hood(p, yellow, "Nylon")]
    # The front: a covered zip with snaps.
    parts.append(front.pocket("Placket", [(-2.6, -90.6), (2.6, -90.6), (2.6, -8.0), (-2.6, -8.0)], "Nylon", yellow, thick=0.34, stitch=navy, count=(9, 60), inset=0.45)[0])
    at, n = front.flat_line([(1.2, -86.0), (1.2, -12.0)], 8)
    parts += [sewing.button("Snap", q + m * 0.34, m, 0.75, "BrushedSteel", None) for q, m in zip(at, n)]
    for side in (-1, 1):
        x0, x1 = side * 6.0, side * 18.0
        lo, hi = min(x0, x1), max(x0, x1)
        parts += front.pocket("Pocket", [(lo, -70.0), (hi, -70.0), (hi, -54.0), (lo, -54.0)], "Nylon", yellow, thick=0.45, stitch=navy)
        parts += front.pocket("Flap", [(lo - 0.5, -58.6), (hi + 0.5, -58.6), (hi + 0.5, -53.0), (lo - 0.5, -53.0)], "Nylon", yellow, thick=0.35, stitch=navy, count=(14, 8), base=0.45)
        q, m = front.flat_line([((lo + hi) / 2, -57.4), ((lo + hi) / 2, -57.0)], 2)
        parts.append(sewing.button("Snap", q[0] + m[0] * 0.8, m[0], 0.75, "BrushedSteel", None))
    # Reflecting tape near the hem and on the sleeves.
    parts.append(ring_band("Tape", [(front, "body"), (back, "body")], 4.2, "Nylon", silver, 0.14, 0, start=9.0))
    for tag in ("L", "R"):
        parts.append(ring_band("Tape", [(s["front" + tag], "sleeve"), (s["back" + tag], "sleeve")], 3.6, "Nylon", silver, 0.14, 0, start=7.0))
        parts.append(ring_band("Cuff", [(s["front" + tag], "sleeve"), (s["back" + tag], "sleeve")], 4.0, "Nylon", yellow, 0.25, 0))
    parts.append(ring_band("Hem", [(front, "body"), (back, "body")], 2.6, "Nylon", yellow, 0.22, 0))
    finish(f"raincoat_{state}", parts, 100.0)


def bathrobe(state):
    blue, cream = "#7ba3ba", "#f1ead9"
    sl.start()
    coat = Coat(length=91.4, neck=8.0, chest=21.5, hem=28.5, waist=(43.0, 6.5, 9.0), sleeve=48.0, cuff=8.6, neck_front=9.0)
    coat.sew(**{**FALL[state], "seed": 21 + state})
    p = coat.over_hanger(coat.hang(frames=45, pressure=0.12, bending=1.2, mass=0.45), 16.5, 4.0)
    shell, fine, flats = sewing.garment("Robe", coat.pattern, p, 2, 0.4, "Terry", blue, ("Terry", blue), lambda v: 0.16 * sl.fbm(v / 1.6, 2, seed=6))
    s = sheets_of(fine, flats)
    front, back = s["front"], s["back"]
    parts = [shell, *hanger(16.5, 4.0)]
    # Shawl collar: from the neck down to the crossing, then one edge runs to the hem.
    parts += [front.strip("Collar", line, 6.0, 0.9, "Terry", cream, count=70, lift=lift) for line, lift in (
        ([(7.6, -1.5), (6.4, -14.0), (0.6, -36.0), (-4.0, -50.0), (-5.2, -92.4)], 0.0),
        ([(-7.6, -1.5), (-6.4, -14.0), (-0.6, -34.0), (2.4, -41.0)], 0.35),
    )]
    neck = np.linspace(-0.1 * np.pi, 1.1 * np.pi, 30)
    parts.append(sl.ribbon_object("Neck", np.stack([8.2 * np.cos(neck), 0.4 + 4.6 * np.sin(neck), np.full(30, SHOULDER + 0.8)], -1), (0, 0, 1.0), 4.5, 0.9, "Terry", cream))
    # The belt: around the waist, a knot, and two ends.
    belt = []
    for sheet, xs in ((front, np.linspace(-1, 1, 30)), (back, np.linspace(1, -1, 30))):
        a = 0.5 + 0.5 * xs * (1 if sheet.flat[0, -1, 0] > sheet.flat[0, 0, 0] else -1)
        _, b = sheet.address(0.0, -43.5)
        belt.append(sheet.point(a, np.full(30, b)) + 0.7 * sheet.normal(a, np.full(30, b)))
    points = np.vstack(belt)
    points = sl.resample(np.vstack([points, points[:1]]), 72)
    for _ in range(4):
        points[1:-1] = 0.5 * points[1:-1] + 0.25 * (points[2:] + points[:-2])
    parts.append(sl.ribbon_object("Belt", points, (0.0, 0.0, 1.0), 4.0, 0.7, "Terry", cream))
    knot, out = front.flat_line([(1.0, -43.5), (1.2, -43.5)], 2)
    knot, out = knot[0] + out[0] * 1.6, out[0]
    lump = tk.box("Knot", (4.4, 2.4, 3.6), tuple(knot), "Terry", cream, bevel=1.1, segments=3)
    parts.append(sl.ruffle(sl.subdivide(lump, 1), 1.4, 0.2, 2))
    tk.uv_cm(parts[-1])
    for x, end, lean in ((-1.2, -81.0, -3.0), (1.6, -76.0, 2.6)):
        line, n = front.flat_line([(x, -45.0), (x + lean * 0.4, -60.0), (x + lean, end)], 34)
        lift = np.interp(np.linspace(0, 1, 34), [0, 0.2, 1.0], [1.6, 1.1, 0.9])[:, None]
        parts.append(sl.ribbon_object("BeltEnd", line + n * lift, np.cross(n, np.gradient(line, axis=0)), 4.0, 0.7, "Terry", cream))
    for side in (-1, 1):
        lo, hi = sorted((side * 7.6, side * 18.4))
        parts += front.pocket("Pocket", [(lo, -72.0), (hi, -72.0), (hi, -57.0), (lo, -57.0)], "Terry", blue, thick=0.6, stitch=None)
        parts += front.pocket("PocketTop", [(lo - 0.3, -59.5), (hi + 0.3, -59.5), (hi + 0.3, -56.0), (lo - 0.3, -56.0)], "Terry", cream, thick=0.45, stitch=None, count=(14, 6), base=0.4)
    for tag in ("L", "R"):
        parts.append(ring_band("Cuff", [(s["front" + tag], "sleeve"), (s["back" + tag], "sleeve")], 6.5, "Terry", cream, 0.7, 0))
    parts.append(ring_band("Hem", [(front, "body"), (back, "body")], 3.0, "Terry", blue, 0.35, 0))
    finish(f"bathrobe_{state}", parts, 100.0)


HOODIE_HEM = -53.2  # the ribbed hem takes over from here


def hoodie(state):
    red, cream, navy = "#9c3d47", "#efe6d4", "#26324a"
    sl.start()
    coat = Coat(length=58.0, neck=7.0, chest=21.5, hem=23.0, sleeve=48.0, cuff=6.0, armhole=20.0, rows=24)
    coat.sew(**{**FALL[state], "seed": 31 + state, "sway": FALL[state]["sway"] * 0.6})
    p = coat.over_hanger(coat.hang(frames=45, pressure=0.25, bending=1.6, mass=0.4), 16.0, 4.0)
    shell, fine, flats = sewing.garment("Hoodie", coat.pattern, p, 2, 0.3, "BedSheet", red, ("Terry", red), lambda v: 0.12 * sl.fbm(v / 2.0, 2, seed=6), cut={"front": HOODIE_HEM, "back": HOODIE_HEM})
    s = sheets_of(fine, flats)
    front, back = s["front"], s["back"]
    parts = [shell, *hanger(16.0, 4.0), *hood(p, red, "BedSheet", 0.95)]
    parts.append(ring_band("Hem", [(front, "body"), (back, "body")], 6.0, "Knit", navy, 0.4, 64, inside=True))
    for tag in ("L", "R"):
        parts.append(ring_band("Cuff", [(s["front" + tag], "sleeve"), (s["back" + tag], "sleeve")], 6.5, "Knit", navy, 0.5, 22))
    # Kangaroo pocket.
    parts += front.pocket("Pocket", ([(-13.0, -51.0), (13.0, -51.0)], [(13.0, -51.0), (12.4, -45.5), (8.0, -34.0)], [(-8.0, -34.0), (8.0, -34.0)], [(-13.0, -51.0), (-12.4, -45.5), (-8.0, -34.0)]),
                          "BedSheet", red, thick=0.55, stitch=cream, count=(26, 16), inset=0.7)
    # A rocket on the chest, in felt.
    rocket = [(0.0, 5.4), (1.3, 3.6), (1.9, 1.4), (1.9, -1.2), (3.6, -3.2), (3.4, -4.8), (1.5, -3.6), (0.9, -4.0), (-0.9, -4.0), (-1.5, -3.6), (-3.4, -4.8), (-3.6, -3.2), (-1.9, -1.2), (-1.9, 1.4), (-1.3, 3.6)]
    flame = [(0.8, -4.3), (1.3, -6.0), (0.5, -5.5), (0.0, -7.4), (-0.5, -5.5), (-1.3, -6.0), (-0.8, -4.3)]
    for name, shape, color in (("Rocket", rocket, cream), ("Flame", flame, "#f0a63a"), ("Port", sl.disc(0.95) + [0, 1.5], navy)):
        felt = sl.flat_shape(name, np.asarray(shape) * 1.2, 0.2, "Canvas", color, edge=0.7)
        parts.append(sl.project(felt, shell, (0.0, 0.0, SHOULDER - 20.5), (1, 0, 0), (0, 0, 1), 0.02 if name != "Port" else 0.2))
    for x, end in ((-3.2, -27.0), (3.4, -24.5)):
        line, n = front.flat_line([(x * 1.3, -6.5), (x, -14.0), (x * 1.05, end)], 30)
        parts.append(sl.tube_object("String", line + n * 0.45, 0.32, 8, "Canvas", cream))
        parts.append(sl.tube_object("Tip", (line + n * 0.45)[-4:], 0.42, 10, "BrushedSteel"))
        parts.append(sewing.button("Eyelet", line[0] + n[0] * 0.2, n[0], 0.7, "BrushedSteel", None, 0.3))
    finish(f"hoodie_{state}", parts, 67.0, [((55, -120, 40), (0, 0, 36), 42), ((30, 95, 62), (0, 0, 46), 36), ((-20, -55, 9), (0, 0, 20), 44)])


def jeans(state):
    orange = "#d98a35"
    sl.start()
    length, waist, hip, crotch = 75.0, 17.0, 20.5, 27.0
    rows, columns = 34, 10
    top = SHOULDER - 1.5
    pattern = sewing.Pattern()
    z = -length * np.linspace(0, 1, rows + 1) ** 0.95
    split = int(np.argmin(np.abs(z + crotch)))
    ids = {}
    sway, seed = (0.0, 5) if state == 0 else (6.0, 13)
    outer = np.interp(-z, [0, 12, crotch, 48, length], [waist, hip - 1.0, hip, 18.0, 18.5])
    inner = np.interp(-z, [0, crotch, 48, length], [0.0, 0.0, 1.8, 0.6])
    for side, tag in ((-1, "L"), (1, "R")):
        t = np.linspace(0, 1, columns + 1)
        x = inner[:, None] * (1 - t) + outer[:, None] * t
        flat = np.stack([side * x, 0 * x, np.repeat(z[:, None], columns + 1, 1)], -1)
        for face, sign in (("front", -1.0), ("back", 1.0)):
            closed = np.where(np.arange(rows + 1) >= split, 1.0, 0.0)[:, None]
            round_leg = np.sqrt(np.clip(1 - (2 * t - 1) ** 2, 0, 1))
            round_hip = np.sqrt(np.clip(1 - t**2, 0, 1))
            depth = 3.4 * (closed * round_leg + (1 - closed) * round_hip) * sl.smoothstep(0.0, 9.0, -flat[..., 2]) + 0.3
            start = flat.copy()
            start[..., 0] *= 1 - 0.05 * sl.smoothstep(-10, -length, flat[..., 2])
            down = sl.smoothstep(-20.0, -length, flat[..., 2])
            wave = sl.fbm(np.stack([flat[..., 0] / 6.0, flat[..., 2] / 22.0, 0 * x + seed], -1), 2, seed=seed)
            start[..., 1] = sign * depth + down * (sway * (1.0 if side > 0 else 0.55) + 2.0 * wave)
            turned = (face == "back") != (side < 0)
            ids[face + tag] = pattern.add(face + tag, flat, start, turned)
    for face in ("front", "back"):
        pattern.sew(ids[face + "L"][: split + 1, 0], ids[face + "R"][: split + 1, 0])
    for tag in ("L", "R"):
        pattern.sew(ids["front" + tag][:, -1], ids["back" + tag][:, -1])
        pattern.sew(ids["front" + tag][split:, 0], ids["back" + tag][split:, 0])
    start, rest, faces = pattern.build()
    pins = np.zeros(len(start))
    for name in ids:
        pins[pattern.pick(ids[name][0])] = 1.0
    sim = cs.ClothSim(0.02)
    cloth = sim.cloth("Jeans", start + [0, 0, top], faces, rest=rest, pins=pins, thickness=0.4, self_collision=False, quality=6, mass=0.5, tension=25.0, compression=25.0, shear=12.0,
                      bending=2.5, air=3.0, pressure=0.45)
    sim.run(50)
    p = sim.positions(cloth)
    sim.close()

    def creases(v):
        # Worn creases behind the knees, at the hips and where the hem was folded.
        knee = np.exp(-(((v[:, 2] - top + 47.0) / 7.0) ** 2)) + 0.8 * np.exp(-(((v[:, 2] - top + 24.0) / 5.0) ** 2)) + 0.7 * np.exp(-(((v[:, 2] - top + 69.0) / 5.0) ** 2))
        return 0.9 * knee * (sl.ridged(v / [6.0, 6.0, 2.6], 2, seed=9) - 0.45) + 0.35 * (sl.ridged(v / [9.0, 9.0, 5.0], 2, seed=4) - 0.45) + 0.08 * sl.fbm(v / 1.8, 2, seed=2)

    shell, fine, flats = sewing.garment("Jeans", pattern, p, 2, 0.32, "Denim", None, ("Canvas", "#a9b6c6"), creases)
    s = sheets_of(fine, flats)
    parts = [shell]
    for tag, side in (("L", -1), ("R", 1)):
        f, b = s["front" + tag], s["back" + tag]
        parts.append(leg_hem(f, b))
        # Double seam down the outside, single one inside.
        for a_, color in ((0.965, orange), (0.90, orange)):
            line, n = f.point(np.full(90, a_), np.linspace(0.02, 0.93, 90)), f.normal(np.full(90, a_), np.linspace(0.02, 0.93, 90))
            parts.append(sewing.fw.stitch_line("Seam", line + n * 0.03, n, color, length=0.5, gap=0.3, thick=0.1))
        # Front pocket with its curved mouth, rivets.
        curve = [(side * 7.5, -0.6), (side * 8.6, -5.0), (side * 12.0, -7.8), (side * 17.6, -8.4)]
        parts.append(f.strip("Mouth", sl.spline(np.array(curve), 24), 0.9, 0.22, "Denim", None, count=24))
        parts.append(f.thread("MouthSeam", sl.spline(np.array(curve) + [0.0, -0.9], 24), orange, length=0.5, gap=0.3, thick=0.1))
        for x, zz in (curve[0], curve[-1]):
            q, n = f.flat_line([(x * 1.0, zz - 1.0), (x * 1.01, zz - 1.0)], 2)
            parts.append(sewing.button("Rivet", q[0] + n[0] * 0.1, n[0], 0.45, "Brass", None, 0.2, rim=False))
        # Back pocket with a wave of thread.
        lo, hi = sorted((side * 4.2, side * 15.6))
        mid = (lo + hi) / 2
        parts += b.pocket("BackPocket", ([(lo + 0.6, -22.0), (mid, -24.4), (hi - 0.6, -22.0)], [(hi - 0.6, -22.0), (hi, -9.0)], [(lo, -9.0), (hi, -9.0)], [(lo + 0.6, -22.0), (lo, -9.0)]),
                          "Denim", None, thick=0.35, stitch=orange)
        parts.append(b.thread("PocketWave", sl.spline([(lo + 1.0, -14.0), (mid - 2.4, -16.4), (mid, -14.6), (mid + 2.4, -16.4), (hi - 1.0, -14.0)], 40), orange, out=0.4, length=0.5, gap=0.3, thick=0.1))
    # Waistband, button, fly, loops.
    ring = []
    for name, way in (("frontL", -1), ("frontR", 1), ("backR", -1), ("backL", 1)):
        a = np.linspace(0, 1, 14)[:: way][:-1]
        ring.append(np.stack([s[name].point(a, np.zeros(13)), s[name].normal(a, np.zeros(13))], 1))
    ring = np.vstack(ring)
    q = ring[:, 0] + ring[:, 1] * [1, 1, 0] * 0.25
    loops = [np.column_stack([q[:, :2] + ring[:, 1, :2] * o, np.full(len(q), top + h)]) for h, o in ((-3.6, 0.0), (-3.4, 0.28), (0.1, 0.28), (0.4, 0.05), (0.2, -0.5), (-2.0, -0.6))]
    verts, faces_ = sl.skin(np.array(loops))
    band = sl.recalc(sl.make_mesh("Waistband", verts, faces_, "Denim"))
    tk.uv_cm(band)
    parts.append(band)
    f = s["frontR"]
    at, n = f.flat_line([(0.4, -1.7), (0.5, -1.7)], 2)
    parts.append(sewing.button("Button", at[0] + n[0] * 0.5, n[0], 0.95, "Brass", None, 0.45))
    parts.append(f.thread("Fly", sl.spline([(3.4, -3.8), (3.2, -13.0), (2.0, -16.8), (0.2, -18.6)], 40), orange, length=0.5, gap=0.3, thick=0.1))
    for name, x in (("frontL", -9.5), ("frontR", 9.5), ("backL", -7.0), ("backR", 7.0)):
        parts.append(s[name].strip("Loop", [(x, 0.0), (x, -4.2)], 1.3, 0.3, "Denim", None, count=8, lift=0.5))
    # A clip hanger.
    bar = np.stack([np.linspace(-15.5, 15.5, 9), np.zeros(9), np.full(9, top + 3.4)], -1)
    parts.append(sl.tube_object("Bar", bar, 0.42, 10, "BrushedSteel"))
    for x in (-13.0, 13.0):
        for y in (-0.62, 0.62):
            parts.append(tk.box("Clip", (3.2, 0.5, 5.4), (x, y, top + 1.0), "ColorPlastic", "#2b2f36", bevel=0.18))
            tk.uv_cm(parts[-1])
    hook = [o for o in hanger(4.0, 0.2) if o.name.startswith("Hook")]
    for o in sl.bpy.data.objects[:]:
        if o.name.startswith(("Hanger", "Collar")):
            sl.bpy.data.objects.remove(o)
    parts += hook
    finish(f"jeans_{state}", parts, 85.0, [((55, -140, 46), (0, 0, 44), 42), ((-22, -58, 9), (0, 0, 20), 44)])


def leg_hem(front, back):
    """The turned up end of a trouser leg."""
    rows = []
    for level, out in ((1.0, -0.3), (1.0, 0.2), (0.992, 0.34), (0.965, 0.34), (0.958, 0.05)):
        ring = []
        for sheet, t in ((front, np.linspace(0, 1, 18, endpoint=False)), (back, 1 - np.linspace(0, 1, 18, endpoint=False))):
            b = np.full(18, level)
            ring.append(sheet.point(t, b) + sheet.normal(t, b) * out)
        rows.append(np.vstack(ring))
    verts, faces = sl.skin(np.array(rows))
    obj = sl.make_mesh("LegHem", verts, faces, "Denim")
    sl.face_away(obj, verts.mean(axis=0))
    tk.uv_cm(obj)
    return obj


ITEMS = {}
for kind in (raincoat, bathrobe, hoodie, jeans):
    for number in (0, 1):
        ITEMS[f"{kind.__name__}_{number}"] = (kind, number)


def main():
    wanted = [a for a in sys.argv if a in ITEMS]
    for name in wanted or ITEMS:
        make, number = ITEMS[name]
        make(number)


if __name__ == "__main__":
    main()
