# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ready-made details: bolts, hoses, chains, springs, fans, lamps, rubber mats. All stand on z = 0 along +Z."""

import math

import numpy as np

from .curve import Q, TAU, area, circle, outline, path, rrect, spline, stadium, star, unit
from .piece import Group, around, box, cylinder, dome, facing, group, lathe, merge, rod, slab, tube
from .skin import Skin


def hexagon(r):
    return outline([(r * math.cos(TAU * k / 6), r * math.sin(TAU * k / 6), 0.0) for k in range(6)])


def bolt(r=0.06, h=0.05, slot="BrushedSteel", washer=True):
    """Hexagon head on a washer."""
    if not Q.fine(1):
        return Group()
    head = lathe([(0, 0.0), (r * 0.98, 0.0), (r * 0.98, h * 0.75), (r * 0.72, h), (0, h)], sides=6).paint(slot)
    if not washer or not Q.fine():
        return group(head)
    return group(head, lathe([(0, -0.01), (r * 1.35, -0.01), (r * 1.35, h * 0.2), (0, h * 0.2)], sides=12).paint(slot))


def rivet(r=0.05, h=0.03, slot="ZincAlloy"):
    return group(dome(r, h, foot=0.012, sides=10 if Q.fine() else 6).paint(slot)) if Q.fine(1) else Group()


def screw(r=0.07, h=0.035, slot="BrushedSteel", cross=True):
    """Pan head with a slot or a cross."""
    if not Q.fine(1):
        return Group()
    out = group(lathe([(0, -0.012), (r, -0.012), (r, h * 0.35), (r * 0.7, h * 0.95), (0, h)], sides=14).paint(slot))
    if Q.fine():
        for a in (0, 90) if cross else (0,):
            out += box((r * 1.25, r * 0.26, h * 0.3), (0, 0, h * 0.93)).turn("Z", a + 20).paint("InteriorDark")
    return out


def along(part, points, direction="Z", up=None):
    """Copies of a part standing at points, all along the same direction."""
    m = facing(direction, up)
    return group(*[part.place(m, p) for p in points]) if len(part) else Group()


def hose(points, r=0.05, corner=0.25, slot="TireRubber", fitting="Brass", ends=(True, True), smooth=False):
    """A rubber hose with crimped sleeves and hexagon nuts at its ends."""
    p = spline(points, 0.14) if smooth else path(points, corner)
    out = group(tube(p, r, ends=0.2).paint(slot))
    if fitting and Q.fine(1):
        for want, at, d in ((ends[0], p[0], p[1] - p[0]), (ends[1], p[-1], p[-2] - p[-1])):
            if want:
                d = unit(d)
                out += cylinder(r * 1.28, r * 2.6, at + d * r * 1.9, d, r * 0.2, sides=12).paint("BrushedSteel")
                out += cylinder(r * 1.62, r * 1.3, at + d * r * 0.45, d, r * 0.15, sides=6).paint(fitting)
    return out


def spring(a, b, radius, wire, turns, slot="Chrome"):
    """A coil spring from a to b."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    n = max(12, int(turns * (14 if radius > 0.04 else 9, 9, 6, 5)[Q.level]))
    t = np.linspace(0, 1, n + 1)
    # The last turns lie flat against the seats.
    h = np.clip((t * turns - 0.6) / (turns - 1.2), 0, 1)
    q = t * turns * TAU
    p = np.stack([np.cos(q) * radius, np.sin(q) * radius, h * np.linalg.norm(b - a)], 1)
    return group(tube(p, wire, sides=(8 if wire > 0.012 else 5, 5, 4, 3)[Q.level]).face(b - a, a).paint(slot))


def leaf_chain(points, pitch=0.15, across=(1, 0, 0), leaves=4, thick=0.032, width=0.1, slot="BrushedSteel"):
    """The flat chain of a fork lift: stacked figure-eight leaves on pins, every other leaf set back by one."""
    p = np.asarray(points, float)
    s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    x = unit(across)
    if Q.level >= 2:
        flat = rrect(leaves * thick * 1.15, width * 0.8, 0.0)
        from .piece import sweep
        return group(sweep(p[:: 2 if len(p) > 8 else 1], flat, up=np.cross(x, unit(p[1] - p[0]))).paint(slot))
    count = max(1, round(s[-1] / pitch))
    at = np.stack([np.interp(np.linspace(0, s[-1], count + 1), s, p[:, k]) for k in range(3)], 1)
    # Hundreds of leaves, each hardly a millimetre wide: six corners read as round.
    a, b = (pitch + width * 0.94) / 2, width / 2
    leaf = outline([(a, b * 0.45), (a - b * 0.6, b), (b * 0.6 - a, b), (-a, b * 0.45), (-a, -b * 0.45), (b * 0.6 - a, -b), (a - b * 0.6, -b), (a, -b * 0.45)])
    out = []
    plate = slab(leaf, -thick * 0.42, thick * 0.42)
    pin = cylinder(width * 0.24, leaves * thick + 0.03, sides=6 if Q.fine() else 5)
    lean = facing(x, (0, 0, 1))
    for i in range(count):
        mid, d = (at[i] + at[i + 1]) / 2, unit(at[i + 1] - at[i])
        m = np.stack([d, np.cross(x, d), x], 1)
        for k in range(leaves):
            if (k + i) % 2 == 0:
                out.append(plate.place(m, mid + x * thick * (k - (leaves - 1) / 2)))
        out.append(pin.place(lean, at[i]))
    out.append(pin.place(lean, at[-1]))
    return group(merge(out).paint(slot))


def blade(r0, r1, chord0, chord1, pitch0, pitch1, thick=0.1, sweep_back=0.0, tip=0.35, fine=(9, 14)):
    """One propeller blade along +X, turning around Z. Angles are measured from the plane of rotation."""
    rows = []
    n = 6
    for i in range(n + 1):
        t = i / n
        r = r0 + (r1 - r0) * t
        c = (chord0 + (chord1 - chord0) * t) * (1.0 if i < n else tip)
        a = math.radians(pitch0 + (pitch1 - pitch0) * t)
        h = thick * (1 - 0.55 * t) * (1.0 if i < n else 0.5)
        # Leading edge, back, trailing edge, belly.
        section = [(-0.5, 0.0), (-0.36, 0.5), (0.0, 0.72), (0.36, 0.3), (0.5, 0.0), (0.36, -0.16), (0.0, -0.3), (-0.36, -0.28)]
        ring_ = []
        for u, w in section:
            y, z = u * c - sweep_back * t * t, w * h
            ring_.append((r, y * math.cos(a) - z * math.sin(a), y * math.sin(a) + z * math.cos(a)))
        rows.append(ring_)
    skin = Skin(rows, ((r0 + r1) / 2, -sweep_back * 0.25, 0.0), loop_v=True)
    return skin.solid(max(3, (fine[0], 6, 4, 2)[Q.level]), (fine[1], 8, 5, 3)[Q.level])


def headlamp(r, depth=0.2, shell="BlackPlastic", bezel="Chrome", lens="HeadlightLens", core=0.56):
    """A round lamp looking along +Z with its glass at z = 0: bucket, bezel, bright reflector bowl and lens."""
    with Q.finer(2.4):
        return _headlamp(r, depth, shell, bezel, lens, core)


def _headlamp(r, depth, shell, bezel, lens, core):
    out = group(
        lathe([(0, -depth), (r * 0.62, -depth, r * 0.3), (r * 1.08, -depth * 0.35, r * 0.2), (r * 1.08, -0.02), (r * 0.98, -0.02), (r * 0.9, -depth * 0.3), (0, -depth * 0.8)]).paint(shell),
        lathe([(r * 0.94, -0.035), (r * 1.16, -0.035, 0.015), (r * 1.13, 0.03, 0.02), (r * 0.98, 0.035, 0.015), (r * 0.94, 0.0)], ring=True).paint(bezel),
        lathe([(0, -depth * 0.7), (r * 0.5, -depth * 0.62, 0.1), (r * 0.97, -0.012), (r * 0.97, -0.03), (0, -depth * 0.79)]).paint("Chrome"),
        dome(r * core, r * 0.3, (0, 0, -depth * 0.42), foot=depth * 0.2).paint(lens).upto(3),
    )
    if Q.fine():
        # Fine wire across the glass, as on work lamps.
        out += ring_of_wire(r)
    return out


def ring_of_wire(r):
    from .piece import ring
    return group(
        ring(r * 0.72, 0.011, (0, 0, 0.012)).paint("Chrome"),
        rod((-r * 0.97, 0, 0.012), (-r * 0.72, 0, 0.012), 0.011).paint("Chrome"),
        rod((r * 0.72, 0, 0.012), (r * 0.97, 0, 0.012), 0.011).paint("Chrome"),
        rod((0, -r * 0.97, 0.012), (0, -r * 0.72, 0.012), 0.011).paint("Chrome"),
        rod((0, r * 0.72, 0.012), (0, r * 0.97, 0.012), 0.011).paint("Chrome"),
    )


def taillamp(r, depth=0.16, lens="TaillightLens", bezel="Chrome"):
    """A small round lamp with a stepped lens."""
    with Q.finer(2.4):
        return _taillamp(r, depth, lens, bezel)


def _taillamp(r, depth, lens, bezel):
    return group(
        lathe([(0, -depth), (r * 1.12, -depth), (r * 1.12, -0.01, 0.01), (0, -0.01)]).paint("BlackPlastic"),
        lathe([(r * 0.86, -0.02), (r * 1.2, -0.02, 0.01), (r * 1.14, 0.04, 0.018), (r * 0.92, 0.04, 0.012), (r * 0.86, 0.01)], ring=True).paint(bezel),
        lathe([(0, -0.02), (r * 0.87, -0.02), (r * 0.87, 0.02, 0.01), (r * 0.62, 0.03, 0.01), (r * 0.58, 0.055, 0.012), (r * 0.3, 0.06, 0.01), (r * 0.26, 0.085, 0.015), (0, 0.095)]).paint(lens).upto(3),
    )


def emblem(size, back="Chrome", front="TrimPaint"):
    """The badge of the two loaders: a hexagon with a double arrow that lifts a block."""
    # Drawn one centimetre wide and shrunk afterwards, so its roundings may be as much coarser.
    with Q.finer(size):
        s = 0.5
        hexa = outline([(s * math.sin(TAU * k / 6), s * math.cos(TAU * k / 6), s * 0.18) for k in range(6)])
        inner = outline([(s * 0.84 * math.sin(TAU * k / 6), s * 0.84 * math.cos(TAU * k / 6), s * 0.14) for k in range(6)])
        plate = group(slab(hexa, -0.08, 0.095, r=0.03, r_lo=0.0, holes=[inner]).paint(back), slab(inner.grown(0.01), -0.08, 0.03).paint(front))
        if size > (0.0, 0.2, 9.0, 9.0)[Q.level]:
            def arrow(y, w, t):
                return outline([(-w, y), (0, y + w * 0.62), (w, y), (w, y + t), (0, y + w * 0.62 + t), (-w, y + t)], 0.025)
            plate += slab(arrow(-s * 0.5, s * 0.48, s * 0.2), 0.0, 0.09, r=0.018, r_lo=0.0).paint(back)
            plate += slab(arrow(-s * 0.14, s * 0.48, s * 0.2), 0.0, 0.09, r=0.018, r_lo=0.0).paint(back)
            plate += slab(rrect(s * 0.34, s * 0.3, 0.03, 0, s * 0.55), 0.0, 0.09, r=0.018, r_lo=0.0).paint(back)
    return plate.scale(size)


def ribbed_mat(w, l, h=0.04, pitch=0.1, slot="BlackPlastic"):
    """A rubber mat with ribs along y."""
    out = group(slab(rrect(w, l, 0.06), -0.02, h, r=0.015, r_lo=0.0).paint(slot))
    if Q.fine(1):
        n = int((w - 0.12) / pitch)
        for i in range(n):
            x = (i - (n - 1) / 2) * pitch
            # Only the upper rims of a rib can ever be seen.
            out += slab(rrect(pitch * 0.42, l - 0.14, 0.0, x, 0), h - 0.009, h + 0.021, r=0.01, r_lo=0.0).paint(slot)
    return out


def hinge(length, r=0.045, slot="ZincAlloy"):
    """A piano hinge along x."""
    out = group(rod((-length / 2, 0, r * 0.6), (length / 2, 0, r * 0.6), r * 0.72).paint("BrushedSteel"))
    n = max(3, round(length / 0.22))
    for i in range(n):
        x = (i + 0.5) / n * length - length / 2
        out += cylinder(r, length / n * 0.86, (x, 0, r * 0.6), "X", r * 0.2).paint(slot)
    return out


def fuel_cap(r=0.14):
    """A knurled filler cap with a grip bar."""
    return group(
        lathe([(0, -0.02), (r * 1.25, -0.02), (r * 1.25, 0.02, 0.01), (r * 1.05, 0.03), (0, 0.03)]).paint("ZincAlloy"),
        slab(star(r, r * 0.92, 20 if Q.fine() else 8, 0.35, 0.35), 0.02, 0.1, r=0.005, r_lo=0.0).paint("Chrome"),
        box((r * 1.5, r * 0.3, 0.05), (0, 0, 0.115), 0.015).paint("Chrome"),
    )


def eye(r=0.16, thick=0.05, slot="ZincAlloy"):
    """A tow eye: a ring standing upright on a foot, in the xz plane."""
    from .piece import ring
    return group(
        ring(r, thick, (0, 0, r + thick * 1.4), "Y").paint(slot),
        lathe([(0, -0.02), (thick * 2.6, -0.02), (thick * 2.6, thick * 0.5, 0.012), (thick * 1.5, thick * 1.5, 0.02), (0, thick * 1.6)]).paint(slot),
    )


def stripes(w, h, pitch=0.32, lean=0.6, thick=0.014, colors=("#f5b800", "#16171a"), r=0.05):
    """A warning plate with slanted bars, centred, facing +Z."""
    from .piece import triangulate, make, _pad
    plate = group(slab(rrect(w, h, r), -0.03, 0.0).paint("ColorPlastic", colors[1]))
    n = int((w + h * lean) / pitch) + 2
    for i in range(-1, n):
        x0 = -w / 2 - h * lean + i * pitch
        bar = clip([(x0, -h / 2), (x0 + pitch / 2, -h / 2), (x0 + pitch / 2 + h * lean, h / 2), (x0 + h * lean, h / 2)], w / 2 - 0.018, h / 2 - 0.018)
        if len(bar) >= 3 and abs(area(np.array(bar))) > 0.02 * h * pitch:
            plate += slab(outline(bar), -0.01, thick).paint("ColorPlastic", colors[0])
    # The colours carry far, so the plate outlives other parts of its size.
    return plate.upto(2 if w > 0.45 else 1)


def flange(r, bore, slot="ZincAlloy", bolts=4):
    """A cast foot around a tube, with a collar and bolts."""
    out = group(lathe([(0, -0.03), (r, -0.03), (r, 0.03, 0.012), (bore * 1.3, 0.04, 0.015), (bore * 1.16, 0.11, 0.02), (0, 0.11)]).paint(slot))
    return out + around(bolt(r * 0.13, r * 0.11).move((r + bore * 1.25) / 2, 0, 0.032), bolts, start=45)


def gauge(r, share=0.4, slot="Chrome"):
    """An instrument facing +Z: bezel, white dial with ticks and a red needle at `share` of its range."""
    out = group(
        lathe([(r * 0.97, -0.05), (r * 1.2, -0.05), (r * 1.2, 0.01, 0.01), (r * 1.04, 0.03, 0.01), (r * 0.97, 0.0)], ring=True).paint(slot),
        cylinder(r, 0.05, (0, 0, -0.02)).paint("ColorPlastic", "#f1ead6"),
    )
    if Q.fine():
        for k in range(9):
            a = math.radians(225 - k * 270 / 8)
            out += box((r * 0.2, r * 0.07, 0.008), (r * 0.78, 0, 0.006)).turn("Z", math.degrees(a)).paint("ColorPlastic", "#16171a")
        out += box((r * 0.8, r * 0.09, 0.008), (r * 0.3, 0, 0.014)).turn("Z", 225 - share * 270).paint("ColorPlastic", "#c8281e")
        out += dome(r * 0.14, 0.014, (0, 0, 0.01)).paint("ColorPlastic", "#16171a")
    return out


def lever(length, color, lean=0.0):
    """A chrome lever with a ball knob in a rubber boot."""
    return group(
        rod((0, 0, 0), (0, 0, length), 0.017).paint("Chrome"),
        lathe([(0, length - 0.01), (0.02, length - 0.01), (0.05, length + 0.04, 0.035), (0.036, length + 0.085, 0.03), (0, length + 0.09)]).paint("ColorPlastic", color),
        lathe([(0, 0), (0.06, 0), (0.05, 0.035, 0.01), (0.04, 0.035), (0.035, 0.07, 0.008), (0, 0.07)]).paint("TireRubber"),
    ).turn("X", lean)


def rolls(width, length, thick, count, slot="Leather", bow=0.05):
    """Tuck-and-roll upholstery lying flat: soft ribs along x, stacked along y, slightly narrower at both ends."""
    out, pitch = Group(), length / count
    for k in range(count):
        t = (k + 0.5) / count * 2 - 1
        out += box((width * (1 - bow * t * t), pitch * 1.03, thick), (0, (k + 0.5) * pitch - length / 2, thick / 2), min(pitch, thick) * 0.42).paint(slot)
    return out


def handle(width, height=0.11, r=0.026, slot="Chrome"):
    """A bow handle along x with a rosette under each foot."""
    out = group(tube(path([(-width / 2, 0, -0.01), (-width / 2, 0, height, height * 0.45), (width / 2, 0, height, height * 0.45), (width / 2, 0, -0.01)]), r).paint(slot))
    for s in (-1, 1):
        out += lathe([(0, -0.01), (r * 1.9, -0.01), (r * 1.9, 0.018, 0.008), (0, 0.022)], (s * width / 2, 0, 0)).paint(slot)
    return out


def mirror_disc(r=0.17):
    """A round driving mirror looking along +Z."""
    with Q.finer(3.0):
        return group(
            lathe([(0, -0.09), (r * 0.6, -0.075, 0.05), (r * 1.06, -0.01, 0.02), (r * 1.06, 0.012, 0.01), (r * 0.94, 0.012), (r * 0.94, 0.0), (0, 0.0)]).paint("BlackPlastic"),
            dome(r * 0.95, 0.018, (0, 0, -0.001)).paint("Chrome").upto(3),
        )


def cleat(length=0.26):
    """A mooring cleat along x."""
    h = length * 0.36
    out = group(slab(stadium(length * 0.62, length * 0.24), -0.02, 0.016, r=0.006).paint("Chrome"))
    for s in (-1, 1):
        out += rod((s * length * 0.15, 0, 0), (s * length * 0.13, 0, h), length * 0.055).paint("Chrome")
    horn = [(x, 0, h + length * 0.05 * (x * 2 / length) ** 2) for x in np.linspace(-length / 2, length / 2, 7)]
    out += tube(horn, [length * k for k in (0.03, 0.05, 0.062, 0.066, 0.062, 0.05, 0.03)]).paint("Chrome")
    return out


def terminal(color):
    """A battery pole with its clamp."""
    return group(
        cylinder(0.05, 0.07, (0, 0, 0.03), r=0.01).paint("ColorPlastic", color),
        cylinder(0.022, 0.05, (0, 0, 0.085), r=0.006).paint("Brass"),
        cylinder(0.034, 0.022, (0, 0, 0.082), sides=6).paint("BrushedSteel"),
    )


def clip(poly, w, h):
    """A polygon cut to the rectangle from (-w, -h) to (w, h)."""
    for axis, limit in ((0, w), (0, -w), (1, h), (1, -h)):
        out = []
        sign = 1 if limit > 0 else -1
        for i, a in enumerate(poly):
            b = poly[(i + 1) % len(poly)]
            ina, inb = a[axis] * sign <= abs(limit), b[axis] * sign <= abs(limit)
            if ina:
                out.append(a)
            if ina != inb:
                t = (limit - a[axis]) / (b[axis] - a[axis])
                out.append((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t))
        poly = out
        if not poly:
            return []
    return [p for i, p in enumerate(poly) if math.dist(p, poly[i - 1]) > 1e-4]


__all__ = [
    "along", "around", "blade", "bolt", "circle", "cleat", "clip", "emblem", "eye", "flange", "fuel_cap", "gauge", "handle",
    "headlamp", "hexagon", "hinge", "hose", "leaf_chain", "lever", "mirror_disc", "ribbed_mat", "rivet", "rolls", "screw",
    "spring", "stripes", "taillamp", "terminal",
]
