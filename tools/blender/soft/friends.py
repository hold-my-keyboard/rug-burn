# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""More stuffed toys, all our own characters. The head points to +Y (-Z in the game).

* `octopus`: "Olga Eightshoes", eight arms on the floor, odd socks on three of them.
* `rabbit`: "Mister Listen", sits and lets his ears hang.

`tools/game model soft/friends --preview [-- name name]`
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import softlib as sl  # noqa: E402
from plush import BLACK, blob, button_eye, embroidery, finish, pile, thread_on  # noqa: E402

tk = sl.tk


def limb(name, line, radius, color, slot="Plush", sides=16, seed=1, amount=0.13, groove=None):
    """A stuffed tube along a line. `radius` gives the thickness for 0..1. `groove` is the direction of a sewn seam."""
    obj = sl.tube_object(name, line, radius, sides, slot, color)
    def func(v, n):
        out = pile(v, n, seed, amount=amount)
        if groove is not None:
            out = out - n * (0.25 * np.exp(-((np.arccos(np.clip(n @ np.asarray(groove, float), -1, 1)) / 0.16) ** 2)))[:, None]
        return out
    return sl.displace(obj, func)


def octopus():
    sl.start()
    coral, cream, felt = "#dd6e58", "#f0dfc4", "#f3b7a0"

    def skull(u, v):
        v = v.copy()
        v[..., :2] *= (1.0 - 0.36 * sl.smoothstep(0.1, -1.0, u[..., 2]))[..., None]
        v[..., 1] -= 1.6 * sl.smoothstep(0.2, 1.0, u[..., 2])
        return v

    head = blob("Head", (10.2, 9.8, 11.4), (0, 0, 13.6), coral, turn=(5, 0, 0), size=(52, 36), shape=skull, seam=lambda u: u[..., 0], seed=4, sag=0.4)
    parts, arms = [head], []
    socks = {1: ("#2f5d86", "#f3ead7"), 4: ("#e6ac3c", "#3b8d89"), 6: ("#7a9a4a", "#c04a39")}
    rng = np.random.default_rng(6)
    for k in range(8):
        a = math.radians(22.5 + 45 * k + rng.uniform(-7, 7))
        length, bend = rng.uniform(21, 26), rng.uniform(0.45, 0.95) * (1 if k % 2 else -1)
        t = np.linspace(0, 1, 40)
        r = 4.0 + length * t
        turn = a + bend * t**2 * (1.25 - 0.4 * t)
        thick = np.interp(t, [0, 0.12, 0.6, 1.0], [3.3, 3.0, 2.3, 1.45])
        lift = np.where(t < 0.25, 2.2 * (1 - t / 0.25) ** 2, 0.0) + rng.uniform(2.2, 5.0) * np.clip((t - 0.72) / 0.28, 0, 1) ** 2
        line = np.stack([r * np.cos(turn), r * np.sin(turn), thick * 0.96 + lift], -1)
        end = lambda s, thick=thick, t=t: float(np.interp(s, t, thick)) * (1.0 if s < 0.93 else math.sqrt(max(0.02, 1 - ((s - 0.93) / 0.075) ** 2)))
        arm = limb(f"Arm{k}", line, end, coral, seed=20 + k, groove=(0, 0, 1.0))
        arms.append(arm)
        out = np.array([math.cos(a), math.sin(a)])
        if k in socks:
            # An odd sock, pulled over the arm; it ends in a turned-down cuff.
            first = int(rng.integers(15, 20))
            main, stripe = socks[k]
            some = line[first:]
            wide = lambda s, end=end, first=first, t=t: end(t[first] + (1 - t[first]) * s) * 1.0 + 0.42
            sock = sl.tube_object("Sock", sl.resample(some, 46), wide, 20, "Knit", main)
            sock = sl.displace(sock, lambda v, n: v + n * (0.16 * sl.fbm(v / 1.6, 2, seed=2))[:, None])
            # The triangles of a tube come ring by ring, first one half of every quad, then the other.
            quads = 45 * 20
            ring = np.arange(len(sock.data.polygons)) % quads // 20
            sock.data.materials.append(tk.material("Knit", stripe))
            sock.data.polygons.foreach_set("material_index", ((ring // 5) % 2 == 1).astype(np.int32))
            cuff = sl.tube_object("Cuff", line[first - 1 : first + 4], lambda s, first=first: float(thick[first]) + 0.75, 24, "Knit", stripe)
            for o in (sock, cuff):
                v = sl.vertices(o)
                v[:, 2] = np.maximum(v[:, 2], 0.02 + 0.1 * (v[:, 2] + 1.0))
                parts.append(sl.set_vertices(o, v))
        else:
            # Suckers of felt on the inside of the curl.
            inner = np.sign(bend)
            for q in np.linspace(0.45, 0.93, 6):
                i = int(q * 39)
                run = line[min(i + 1, 39)] - line[i - 1]
                side = np.cross([0, 0, 1.0], run)
                side = side / np.linalg.norm(side) * inner
                aim = side + np.array([0, 0, 0.35])
                disc = sl.flat_shape("Sucker", sl.disc(0.44 * thick[i], 16), 0.16, "Canvas", cream, edge=0.6)
                parts.append(sl.project(disc, arm, line[i] + aim * 6.0, run, np.cross(aim, run), 0.0))
        parts.append(arm)
    # Face.
    for side in (-1, 1):
        spot = sl.flat_shape("EyeSpot", sl.disc(2.7, 28, 1.12), 0.16, "Canvas", cream, edge=0.8)
        parts.append(sl.project(spot, head, (side * 4.1, 30.0, 15.4), (-1, 0, 0), (0, 0, 1), 0.0))
        parts += button_eye([head, parts[-1]], (side * 3.9, 30.0, 15.2), (0, -1, 0), 1.35)
        cheek = sl.flat_shape("Cheek", sl.disc(1.4, 20), 0.1, "Canvas", felt, edge=0.8)
        parts.append(sl.project(cheek, head, (side * 6.6, 30.0, 11.2), (-1, 0, 0), (0, 0, 1), 0.0))
    parts.append(embroidery(head, [(-2.6, 30, 11.6), (-1.4, 30, 10.5), (0, 30, 10.1), (1.4, 30, 10.5), (2.6, 30, 11.6)], (0, -1, 0), BLACK, 0.22, 34))
    # A felt patch with a heart on the side, a thread seam at the back, the label.
    heart = sl.spline([(0, -1.9), (2.0, 0.2), (1.7, 1.6), (0.7, 1.7), (0, 0.9), (-0.7, 1.7), (-1.7, 1.6), (-2.0, 0.2), (0, -1.9)], 41)[:-1]
    parts.append(sl.project(sl.flat_shape("Heart", heart, 0.14, "Canvas", cream, edge=0.7), head, (-30, 2.0, 19.0), (0, -1, 0), (0, 0.2, 1), 0.0))
    parts.append(thread_on(head, [(0, -30, 22.0), (0, -30, 15.0), (0, -30, 8.0)], (0, 1, 0), "#8c3527", count=40, length=0.6, gap=0.5, thick=0.12))
    parts.append(sl.ribbon_object("Label", [(7.4, -5.2, 5.0), (9.0, -6.4, 4.6), (9.9, -7.2, 3.4)], (0.6, -0.8, 0), 2.4, 0.08, "Canvas", "#f7f4ec"))
    sl.top_solid([head, *arms], "Fabric", 1.3, 2, core=0.5)
    finish("octopus", parts, [((26, 62, 26), (0, 0, 8), 40), ((-48, 46, 10), (0, 0, 8), 42), ((4, 66, 7), (0, 0, 9), 42)])


def rabbit():
    sl.start()
    fur, light, pink, thread = "#b7aea6", "#efe7da", "#e2a79b", "#6d625a"
    middle = lambda u: u[..., 0]

    def pear(u, v):
        v = v.copy()
        v[..., :2] *= (1.0 - 0.30 * sl.smoothstep(-0.2, 1.0, u[..., 2]))[..., None]
        return v

    body = blob("Body", (7.4, 6.6, 8.8), (0, -1.2, 8.4), fur, size=(36, 28), shape=pear, seam=middle, seed=3, sag=0.25)
    head = blob("Head", (6.6, 6.5, 6.0), (0, 0.4, 20.4), fur, turn=(-4, 0, -7), size=(38, 28), seam=middle, seed=5)
    parts, limbs = [body, head], []
    for side in (-1, 1):
        tag = "R" if side > 0 else "L"
        # Ears: flat, filled only a little; one hangs in front of the shoulder, one behind it.
        t = np.linspace(0, 1, 30)
        fore = 2.6 if side > 0 else -2.4
        line = np.stack([side * (2.6 + 6.2 * np.sin(t * 1.75)), 0.2 + fore * t**1.4, 25.2 + 3.6 * np.sin(t * 2.6) - 17.0 * t**1.55], -1)
        wide = lambda s: 0.25 + 2.55 * math.sin(math.pi * min(max(0.13 + 0.80 * s, 0.02), 0.985)) ** 0.75
        run = np.gradient(line, axis=0)
        run /= np.linalg.norm(run, axis=1, keepdims=True)
        across = np.cross(run, np.cross(run, [0, 1.0, 0]))
        across /= np.linalg.norm(across, axis=1, keepdims=True)
        out = np.cross(run, across) * side
        out *= np.sign((out * (line - [0, 0, 20.0])).sum())
        for name, slot, color, scale, lift, thick in (("Ear" + tag, "Plush", fur, 1.0, 0.0, 0.62), ("EarFelt" + tag, "Canvas", pink, 0.62, 0.0, 0.70)):
            m = 20
            a = np.linspace(0, 2 * np.pi, m, endpoint=False)
            w = np.array([wide(s) for s in t]) * scale
            pick = slice(3, -3) if scale < 1 else slice(None)
            loops = line[pick][:, None] + across[pick][:, None] * (w[pick][:, None] * np.cos(a))[..., None] + out[pick][:, None] * (thick * np.minimum(1.0, w[pick])[:, None] * np.sin(a))[..., None]
            verts, faces = sl.skin(loops, True, True)
            ear = sl.recalc(sl.make_mesh(name, verts, faces, slot, color))
            tk.uv_cm(ear)
            if scale == 1.0:
                ear = sl.displace(ear, lambda v, n: pile(v, n, 41 + side, amount=0.1))
            parts.append(ear)

        def taper(u, v):
            v = v.copy()
            v[..., :2] *= (1.0 + 0.25 * sl.smoothstep(0.6, -0.8, u[..., 2]))[..., None]
            return v

        arm = blob("Arm" + tag, (2.3, 2.3, 6.4), (side * 6.6, 2.0, 10.2), fur, turn=(34, side * -16, side * 6), size=(20, 20), shape=taper, seam=lambda u: u[..., 1], seed=11 + side, sag=0.25)
        leg = blob("Leg" + tag, (3.1, 3.0, 7.0), (side * 5.0, 7.2, 3.0), fur, turn=(84, 0, side * -14), size=(22, 22), shape=taper, seam=lambda u: u[..., 0], seed=17 + side, sag=0.12)
        limbs += [arm, leg]
        toe = np.array([side * 5.0 + side * 5.0, 27.0, 3.0])
        sole = sl.flat_shape("Sole", sl.disc(1.95, 24, 1.2), 0.18, "Canvas", light, edge=0.8)
        parts.append(sl.project(sole, leg, toe, (-1, side * 0.25, 0), (0, 0, 1.0), 0.12))
    parts += limbs
    parts.append(blob("Tail", (2.6, 2.5, 2.5), (0, -8.0, 3.6), light, size=(18, 14), seed=31, amount=0.3))
    muzzle = blob("Muzzle", (3.1, 2.2, 2.3), (-0.8, 6.2, 18.8), light, turn=(-4, 0, -7), size=(24, 18), seam=middle, seed=8)
    parts.append(muzzle)
    parts.append(blob("Nose", (0.95, 0.6, 0.7), (-0.95, 8.25, 19.9), pink, size=(14, 10), slot="ColorLeather", seed=2, amount=0.0))
    parts.append(embroidery(muzzle, [(-2.9, 20, 18.7), (-2.2, 20, 18.0), (-1.4, 20, 18.0), (-0.95, 20, 18.6), (-0.5, 20, 18.0), (0.3, 20, 18.0), (1.0, 20, 18.7)], (0, -1, 0), BLACK, 0.16, 30))
    for side in (-1, 1):
        parts += button_eye(head, (side * 3.0 - 0.7, 20.0, 21.6), (0, -1, 0), 0.95)
    # A knitted scarf in stripes, wound once around the neck.
    b = np.linspace(0, 2 * np.pi, 72)
    neck = np.stack([5.9 * np.cos(b), -0.4 + 5.7 * np.sin(b), 14.9 + 0.5 * np.sin(b)], -1)
    for k in range(12):
        some = neck[k * 6 : k * 6 + 7]
        parts.append(sl.tube_object("Scarf", some, lambda s: 1.45, 14, "Knit", ("#3b8d89", "#f0dfc4")[k % 2], flat=0.25))
    tail = sl.spline([(2.4, 5.2, 14.6), (3.2, 6.8, 12.4), (3.0, 7.0, 8.4), (3.6, 6.6, 6.2)], 24)
    for k in range(4):
        parts.append(sl.ribbon_object("ScarfEnd", tail[k * 6 : k * 6 + 7] if k < 3 else tail[k * 6 - 1 :], (1.0, 0.2, 0.0), 3.0, 0.7, "Knit", ("#f0dfc4", "#3b8d89")[k % 2]))
    belly = sl.flat_shape("Belly", sl.disc(3.9, 30, 1.2), 0.2, "Plush", light, edge=1.0)
    parts.append(sl.project(belly, body, (0, 20, 7.6), (-1, 0, 0), (0, 0, 1), 0.0))
    parts.append(thread_on(body, [(0.0, -14.0, 13.0), (0.0, -16.0, 9.0), (0.0, -14.0, 6.0)], (0, 1, 0), thread, count=24, length=0.6, gap=0.5, thick=0.12))
    parts.append(sl.ribbon_object("Label", sl.spline([(6.6, -3.0, 5.0), (8.2, -3.6, 4.7), (9.0, -3.8, 3.7)], 12), (0.0, 1.0, 0.0), 2.2, 0.08, "Canvas", "#f7f4ec"))
    for o in [body, head, *limbs]:
        sl.hull_of(o, "Fabric", o.name.lower())
    finish("rabbit", parts, [((28, 52, 18), (0, 0, 13), 32), ((-46, 26, 24), (0, 0, 13), 34), ((4, 50, 8), (0, 0, 13), 34)])


ITEMS = {f.__name__: f for f in (octopus, rabbit)}


def main():
    wanted = [a for a in sys.argv if a in ITEMS]
    for name in wanted or ITEMS:
        ITEMS[name]()


if __name__ == "__main__":
    main()
