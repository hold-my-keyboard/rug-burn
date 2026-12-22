# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Outlines in two numbers, and the triangles between them: the flat half of a pressed sheet (tank_surf.py).

A loop is a closed line of points (u, v), a line an open one. Outer loops run counter-clockwise, holes clockwise.
"""

import math

import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

from tank_geo import dedupe, unit

# ---------------------------------------------------------------------------------------------
# Lines and loops


def refine(line, step):
    """Adds points so that no segment is longer than `step`."""
    line = np.asarray(line, dtype=float)
    out = [line[:1]]
    for a, b in zip(line, line[1:]):
        n = max(1, math.ceil(np.linalg.norm(b - a) / step - 1e-9))
        out.append(a + (b - a) * (np.arange(1, n + 1) / n)[:, None])
    return np.concatenate(out)


def refine_loop(loop, step):
    loop = np.asarray(loop, dtype=float)
    return refine(np.concatenate((loop, loop[:1])), step)[:-1]


def signed_area(loop):
    x, y = np.asarray(loop, dtype=float).T
    return 0.5 * float((x * np.roll(y, -1) - np.roll(x, -1) * y).sum())


def inside(points, loop):
    """Which points lie in a closed outline."""
    points, loop = np.asarray(points, dtype=float), np.asarray(loop, dtype=float)
    result = np.zeros(len(points), dtype=bool)
    ax, ay = loop.T
    bx, by = np.roll(ax, -1), np.roll(ay, -1)
    for part in range(0, len(points), 4000):
        x, y = points[part : part + 4000].T
        x, y = x[:, None], y[:, None]
        cross = (ay > y) != (by > y)
        with np.errstate(divide="ignore", invalid="ignore"):
            left = x < (bx - ax) * (y - ay) / (by - ay) + ax
        result[part : part + 4000] = (cross & left).sum(axis=1) % 2 == 1
    return result


def distance(points, line, closed=False):
    """Distance to a line or loop, with the index of and the position on the closest segment."""
    points, line = np.asarray(points, dtype=float), np.asarray(line, dtype=float)
    a = line if closed else line[:-1]
    b = np.roll(line, -1, axis=0) if closed else line[1:]
    if len(a) == 0:
        return np.linalg.norm(points - line[0], axis=1), np.zeros(len(points), int), np.zeros(len(points))
    ab = b - a
    size = np.maximum((ab**2).sum(axis=1), 1e-18)
    best, index, share = (np.empty(len(points)), np.empty(len(points), int), np.empty(len(points)))
    for part in range(0, len(points), 2000):
        q = points[part : part + 2000]
        t = np.clip(((q[:, None] - a) * ab).sum(axis=2) / size, 0.0, 1.0)
        d = np.linalg.norm(q[:, None] - (a + t[..., None] * ab), axis=2)
        i = d.argmin(axis=1)
        rows = np.arange(len(q))
        best[part : part + 2000], index[part : part + 2000], share[part : part + 2000] = d[rows, i], i, t[rows, i]
    return best, index, share


def ccw(loop):
    loop = np.asarray(dedupe(np.asarray(loop, dtype=float).tolist()), dtype=float)
    return loop if signed_area(loop) > 0 else loop[::-1]


def move_loop(loop, d):
    """A counter-clockwise loop moved inward by `d`."""
    p = np.asarray(loop, dtype=float)
    ahead = unit(np.roll(p, -1, axis=0) - p)
    behind = np.roll(ahead, 1, axis=0)
    middle = unit(np.stack((-(ahead + behind)[:, 1], (ahead + behind)[:, 0]), axis=1))
    stretch = 1.0 / np.clip((middle * np.stack((-ahead[:, 1], ahead[:, 0]), axis=1)).sum(axis=1), 0.35, 1.0)
    return p + middle * (d * stretch)[:, None]


def around(line, d, closed):
    """The line at distance `d` around an open line (one loop with round ends) or a loop (two loops)."""
    if closed:
        yield move_loop(line, d), True
        yield move_loop(line, -d), True
        return
    ahead = unit(np.diff(line, axis=0))
    tangent = unit(np.concatenate((ahead[:1], ahead[1:] + ahead[:-1], ahead[-1:])))
    side = np.stack((-tangent[:, 1], tangent[:, 0]), axis=1)
    loop = [line - side * d]
    for end, n in ((-1, side[-1]), (0, -side[0])):
        t = np.array((n[1], -n[0]))
        a = np.array((-0.6, 0.0, 0.6))
        loop.append(line[end] + d * (np.cos(a)[:, None] * t + np.sin(a)[:, None] * n))
        if end == -1:
            loop.append((line + side * d)[::-1])
    yield np.concatenate(loop), True


# ---------------------------------------------------------------------------------------------
# Triangles


def fill(loops, lines, free, slack):
    """Triangles between closed loops, with edges along `lines` and extra vertices at `free`."""
    verts, edges, rim = [], [], 0
    for number, (line, closed) in enumerate(list(zip(loops, [True] * len(loops))) + list(lines)):
        base = len(verts)
        verts += [Vector(p) for p in line]
        count = len(line)
        edges += [(base + i, base + (i + 1) % count) for i in range(count if closed else count - 1)]
        if number < len(loops):
            rim = len(edges)
    if free is not None and len(free):
        if slack > 0:
            known = np.array([tuple(v) for v in verts])
            near = np.full(len(free), np.inf)
            for part in range(0, len(free), 1000):
                q = free[part : part + 1000, None] - known[None]
                near[part : part + 1000] = np.sqrt((q**2).sum(axis=2).min(axis=1))
            free = free[near > slack]
        verts += [Vector(p) for p in free]
    out_v, out_e, out_f, source, edge_source, _ = delaunay_2d_cdt(verts, edges, [], 0, 1e-7)
    uv = np.array([tuple(v) for v in out_v])
    tris = np.array([f for f in out_f if len(f) == 3], dtype=int)
    walls = {frozenset(e) for e, origin in zip(out_e, edge_source) if any(o < rim for o in origin)}
    a, b, c = (uv[tris[:, k]] for k in range(3))
    area = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
    tris[area < 0] = tris[area < 0][:, ::-1]
    tris = tris[_within(tris, np.abs(area), uv, loops, walls)]
    # Where points of several lines lie exactly in a row, the flat triangle between them is missing, or it is
    # there but nobody's neighbour.
    flat, lonely = [], set()
    for walk, _ in borders(tris):
        if len(walk) > 2 and abs(signed_area(uv[walk])) < 1e-7:
            if len(walk) == 3 and (alone := np.nonzero(np.isin(tris, walk).all(axis=1))[0]).size:
                lonely.update(alone.tolist())
            else:
                flat += [(walk[0], walk[i + 1], walk[i]) for i in range(1, len(walk) - 1)]
    tris = np.delete(tris, sorted(lonely), axis=0)
    return uv, np.concatenate((tris, np.array(flat, dtype=int).reshape(-1, 3))), source


def _within(tris, area, uv, loops, walls):
    """Which triangles lie between the loops. Decided for whole areas bounded by the loops, not one by one:
    slivers along a straight rim have no inside of their own, and leaving one out would tear the sheet."""
    parent = list(range(len(tris)))

    def root(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    owner = {}
    for t, (a, b, c) in enumerate(tris.tolist()):
        for edge in (frozenset((a, b)), frozenset((b, c)), frozenset((c, a))):
            if edge in walls:
                continue
            other = owner.setdefault(edge, t)
            if other != t:
                parent[root(other)] = root(t)
    group = np.fromiter((root(t) for t in range(len(tris))), dtype=np.int64, count=len(tris))
    keep = np.zeros(len(tris), dtype=bool)
    for g in np.unique(group):
        mine = np.nonzero(group == g)[0]
        largest = mine[area[mine].argmax()]
        if area[mine].sum() < 1e-9:
            continue
        middle = uv[tris[largest]].mean(axis=0)[None]
        keep[mine] = inside(middle, loops[0])[0] and not any(inside(middle, hole)[0] for hole in loops[1:])
    return keep


def borders(tris):
    """Closed walks along the edges that only one triangle uses, and that triangle for each edge."""
    owner = {}
    for t, (a, b, c) in enumerate(tris.tolist()):
        for e in ((a, b), (b, c), (c, a)):
            owner[e] = t
    following = {}
    for (a, b), t in owner.items():
        if (b, a) not in owner:
            following.setdefault(a, []).append((b, t))
    while following:
        start = next(iter(following))
        walk, used, here = [], [], start
        while here in following:
            choices = following[here]
            to, t = choices.pop()
            if not choices:
                del following[here]
            walk.append(here)
            used.append(t)
            here = to
            if here == start:
                break
        yield walk, used


def leaks(faces, verts):
    """How many edges do not have exactly one neighbour. A closed sheet has none; an outline that folds over
    itself, or a feature that crosses the rim, tears it. Pinholes smaller than a hair do not count."""
    total = len(verts)
    sizes = np.fromiter((len(f) for f in faces), dtype=np.int64, count=len(faces))
    a = np.fromiter((i for f in faces for i in f), dtype=np.int64, count=int(sizes.sum()))
    following = np.arange(len(a)) + 1
    ends = np.cumsum(sizes)
    following[ends - 1] = ends - sizes
    b = a[following]
    keep = np.linalg.norm(verts[a] - verts[b], axis=1) > 0.012
    there, back = np.sort(a[keep] * total + b[keep]), np.sort(b[keep] * total + a[keep])
    return int((there != back).sum() + (there[1:] == there[:-1]).sum())
