# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Running gear both crawlers share: solid axles, coil-overs, four-link bars and drive shafts.

The game moves `Axle_F` and `Axle_R` with the wheels. Everything that hangs between chassis and axle is a strut:
its node sits at the chassis end, an empty `<name>_End` marks the other end, and the node's own -Z (the
game's -Y) points at it, so the game can aim and stretch it.
"""

import numpy as np
from mathutils import Vector

import sculpt as sd
from crawler_kit import Kit


def along(a, b, t):
    """Point on the way from `a` to `b`, `t` centimetres from `a` (from `b` if negative)."""
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    return a + d * t if t >= 0 else b + d * t


# ---------------------------------------------------------------------------------------------
# Struts


def coilover(model, name, top, bottom, spring, body="Chrome", radius=0.15, wire=0.034, turns=6.5, reservoir=(0, 1, 0)):
    """One coil-over shock. Three nodes: the stretching spring with the middle tube, the damper body that stays with
    the upper mount, and the rod with the spring seat that stays with the lower one."""
    top, bottom = Vector(top), Vector(bottom)
    length = (bottom - top).length
    main = Kit()
    main.spring(along(top, bottom, 0.1), along(top, bottom, -0.1), radius, wire, turns, "ColorPlastic", spring)
    main.rod(along(top, bottom, 0.05), along(top, bottom, -0.05), 0.045, "BrushedSteel", sides=8)
    strut = model.node(name, [main], origin=top, aim=bottom)

    axis = (bottom - top).normalized()
    across = Vector((1, 0, 0))
    upper = Kit()
    upper.rod(top - across * 0.07, top + across * 0.07, 0.06, body, sides=10, edge=0.012)
    upper.rod(top - across * 0.095, top + across * 0.095, 0.03, "ZincAlloy", sides=6)
    upper.rod(along(top, bottom, 0.02), along(top, bottom, 0.38 * length), 0.092, body, sides=14, edge=0.015)
    upper.rod(along(top, bottom, 0.075), along(top, bottom, 0.115), radius + wire * 1.2, body, sides=14, edge=0.012)
    for k in range(2):
        at = 0.38 * length - 0.05 - 0.055 * k
        upper.rod(along(top, bottom, at), along(top, bottom, at + 0.024), 0.1, "Gunmetal", sides=10)
    if reservoir:
        side = Vector(reservoir) * (radius + wire + 0.085)
        upper.rod(top + side + axis * 0.1, top + side + axis * 0.52, 0.062, body, sides=12, edge=0.015)
        upper.rod(top + side + axis * 0.06, top + side + axis * 0.1, 0.045, "BlackPlastic", sides=10)
        upper.tube([top + axis * 0.02, top + side * 0.6 + axis * 0.0, top + side + axis * 0.08], 0.026, "BlackPlastic",
                   sides=6, radius=0.05, steps=3)
    model.node(f"{name}_Upper", [upper], origin=top, parent=strut, aim=bottom)

    lower = Kit()
    lower.rod(bottom - across * 0.06, bottom + across * 0.06, 0.055, body, sides=10, edge=0.012)
    lower.rod(bottom - across * 0.09, bottom + across * 0.09, 0.028, "ZincAlloy", sides=6)
    lower.rod(along(top, bottom, -0.115), along(top, bottom, -0.075), radius + wire * 1.2, body, sides=14)
    lower.rod(along(top, bottom, -0.3 * length), along(top, bottom, -0.02), 0.055, "Chrome", sides=10)
    model.node(f"{name}_Lower", [lower], origin=bottom, parent=strut, aim=bottom + axis)
    model.end(f"{name}_End", bottom, strut)
    return strut


def link(model, name, a, b, r=0.065, slot="BrushedSteel", color=None):
    """A four-link bar from the chassis `a` to the axle `b` with a joint at each end."""
    a, b = Vector(a), Vector(b)
    k = Kit()
    k.rod(along(a, b, 0.1), along(a, b, -0.1), r, slot, color, sides=11, edge=0.02)
    for p, inward in ((a, along(a, b, 0.16)), (b, along(a, b, -0.16))):
        k.ball(p, r * 1.25, "Chrome", sides=8)
        k.rod(p, inward, r * 0.62, "ZincAlloy", sides=8)
        k.rod(p + (inward - p) * 0.62, p + (inward - p) * 0.9, r * 1.12, "ZincAlloy", sides=6)
        k.rod(p - Vector((0.085, 0, 0)), p + Vector((0.085, 0, 0)), 0.03, "ZincAlloy", sides=6)
    strut = model.node(name, [k], origin=a, aim=b)
    model.end(f"{name}_End", b, strut)
    return strut


def shaft(model, name, a, b, r=0.07):
    """A drive shaft with universal joints and a splined slip joint."""
    a, b = Vector(a), Vector(b)
    k = Kit()
    k.rod(along(a, b, 0.12), along(a, b, -0.12), r, "BrushedSteel", sides=14)
    k.rod(along(a, b, 0.2), along(a, b, 0.5), r * 1.35, "Gunmetal", sides=14, edge=0.02)
    for i in range(3):
        k.rod(along(a, b, 0.53 + 0.05 * i), along(a, b, 0.555 + 0.05 * i), r * 1.2, "BlackPlastic", sides=10)
    for p, inner in ((a, along(a, b, 0.14)), (b, along(a, b, -0.14))):
        axis = (inner - p).normalized()
        side = axis.orthogonal().normalized()
        up = axis.cross(side)
        for d in (side, up):
            k.rod(p - d * r * 1.5, p + d * r * 1.5, r * 0.42, "ZincAlloy", sides=8)
        for s in (-1, 1):
            k.rod(p + side * s * r * 1.2, inner + side * s * r * 0.8, r * 0.45, "BrushedSteel", sides=8)
        k.rod(inner - axis * 0.02, inner + axis * 0.03, r * 1.3, "BrushedSteel", sides=12)
        k.ball(p, r * 0.7, "ZincAlloy", sides=10)
    strut = model.node(name, [k], origin=a, aim=b)
    model.end(f"{name}_End", b, strut)
    return strut


# ---------------------------------------------------------------------------------------------
# Axles


def _bracket(tube_at, tube, pin):
    """Outline in (y, z) of an ear that grips a tube and carries a pin."""
    dy, dz = pin[0] - tube_at[0], pin[1] - tube_at[1]
    length = (dy * dy + dz * dz) ** 0.5
    dy, dz = dy / length, dz / length
    wide = tube * 0.92
    return [(tube_at[0] - dz * wide, tube_at[1] + dy * wide), (tube_at[0] + dz * wide, tube_at[1] - dy * wide),
            (pin[0] + dz * 0.075, pin[1] - dy * 0.075), (pin[0] + dz * 0.045 + dy * 0.06, pin[1] - dy * 0.045 + dz * 0.06),
            (pin[0] - dz * 0.045 + dy * 0.06, pin[1] + dy * 0.045 + dz * 0.06), (pin[0] - dz * 0.075, pin[1] + dy * 0.075)]


def axle(model, name, hub, reach, pumpkin=0.34, tube=0.145, offset=0.0, toward=-1, portal=0.0, housing="Gunmetal", cover="Chrome",
         truss="TrimPaint", links=(), shocks=(), triangles=1900):
    """A solid axle in one node, origin in its middle.

    `hub` is the middle at wheel height, `reach` where the steering ball sits, `toward` the direction of the pinion
    along y. With `portal` the tube runs that much higher than the wheels and ends in gear boxes.
    `links` and `shocks` are the points the struts are bolted to; each gets a bracket down to the tube.
    """
    _, hy, hz = hub
    tz = hz + portal
    ox = offset

    def casting(x, y, z):
        ax = np.abs(x)
        f = sd.rod(x, y, z, (-reach, hy, tz), (reach, hy, tz), tube)
        # The housing: a squashed ball with a flat, bolted cover and a snout for the pinion.
        ball = (np.sqrt(((x - ox) / 1.12) ** 2 + ((y - hy) / 0.86) ** 2 + (z - tz) ** 2) - pumpkin) * 0.9
        f = sd.blend(f, ball, 0.2)
        snout = sd.rod(x, y, z, (ox, hy, tz + 0.03), (ox, hy + toward * (pumpkin + 0.26), tz + 0.05), 0.15, 0.1)
        f = sd.blend(f, snout, 0.14)
        rim = sd.drum(x, y, z, (ox, hy - toward * pumpkin * 0.66, tz), (ox, hy - toward * pumpkin * 0.92, tz),
                      pumpkin * 0.93, 0.02)
        f = sd.join(f, rim, 0.03)
        # Ribs along the bottom of the tubes.
        rib = np.maximum(np.maximum(np.abs(y - hy) - 0.022, np.abs(z - (tz - tube)) - 0.05), ax - reach + 0.2)
        f = sd.join(f, rib, 0.02)
        flange = sd.drum(ax, y, z, (reach - 0.2, hy, tz), (reach - 0.12, hy, tz), tube + 0.085, 0.02)
        f = sd.join(f, flange, 0.02)
        if portal:
            case = sd.box(ax, y, z, (reach + 0.02, hy, hz + portal * 0.5), (0.24, 0.42, portal + 0.46), 0.1)
            f = sd.blend(f, case, 0.06)
        return f

    lo = (-reach - 0.4, hy - pumpkin - 0.5, hz - pumpkin - 0.35)
    hi = (reach + 0.4, hy + pumpkin + 0.5, tz + pumpkin + 0.25)
    parts = [sd.carve(casting, lo, hi, housing, triangles=triangles, h=0.02, sym=offset == 0, label=name)]

    k = Kit()
    back = hy - toward * pumpkin * 0.9
    # Finned cover with a ring of bolts and a drain plug.
    k.lathe([(pumpkin * 0.76, 0), (pumpkin * 0.74, 0.05), (pumpkin * 0.6, 0.12), (pumpkin * 0.3, 0.16), (0, 0.17)], cover,
            (ox, back, tz), (0, -toward, 0), sides=24)
    for i in range(5):
        x = ox + (i - 2) * pumpkin * 0.24
        tall = (1 - (i - 2) ** 2 * 0.14) * pumpkin * 1.05
        k.box((x, back - toward * 0.11, tz), (0.03, 0.15, tall), cover, bevel=0.012)
    k.bolts([(ox + pumpkin * 0.84 * np.cos(a), back + toward * 0.01, tz + pumpkin * 0.84 * np.sin(a))
             for a in np.arange(10) * np.pi / 5], (0, -toward, 0), 0.027, washer=False)
    snout = hy + toward * (pumpkin + 0.28)
    k.rod((ox, snout, tz + 0.05), (ox, snout + toward * 0.07, tz + 0.052), 0.125, "BrushedSteel", sides=18, edge=0.02)
    # The seam of the mould runs along both sides of the tubes.
    for side in (-1, 1):
        for a, b in ((-reach + 0.22, ox - pumpkin - 0.12), (ox + pumpkin + 0.12, reach - 0.22)):
            k.box(((a + b) / 2, hy + side * tube, tz), (b - a, 0.02, 0.014), housing, bevel=0)

    # Closed steering knuckles: a ball looks right at any steering angle, the wheel hub turns around it.
    for s in (-1, 1):
        x = s * (reach + (0.16 if portal else 0.1))
        k.lathe([(0.12, -0.2), (0.2, -0.13), (0.235, 0.0), (0.2, 0.13), (0.13, 0.19)], "Chrome", (x, hy, hz), (s, 0, 0),
                sides=22)
        k.bolts([(s * (reach - 0.115), hy + (tube + 0.05) * np.cos(a), tz + (tube + 0.05) * np.sin(a))
                 for a in np.arange(8) * np.pi / 4 + 0.39], (s, 0, 0), 0.024, washer=False)
        if portal:
            k.bolts([(s * (reach + 0.135), hy + dy, hz + portal * 0.5 + dz) for dy in (-0.15, 0.15)
                     for dz in (-portal * 0.5 - 0.1, 0.0, portal * 0.5 + 0.1)], (s, 0, 0), 0.027, washer=False)

    # Truss over the tube: bent bar, struts and gussets in the accent colour.
    peak = tz + pumpkin + 0.04
    if truss:
        r, wide = 0.042, 0.36  # fits between the frame rails when the axle is all the way up
        k.tube([(-reach + 0.16, hy, tz + tube * 0.7), (ox - wide, hy, peak), (ox + wide, hy, peak), (reach - 0.16, hy, tz + tube * 0.7)],
               r, truss, radius=0.15, sides=10)
        for x in (ox - wide, ox + wide):
            k.tube([(x, hy, peak), (x + (0.1 if x > ox else -0.1), hy, tz + 0.1)], r * 0.8, truss, sides=8)
    # Tie rod with the hydraulic steering ram.
    ty = hy - toward * (pumpkin + 0.13)
    k.rod((-reach - 0.1, ty, hz - 0.02), (reach + 0.1, ty, hz - 0.02), 0.042, "BrushedSteel", sides=10)
    k.rod((-0.52, ty - toward * 0.0, hz - 0.02), (0.26, ty, hz - 0.02), 0.082, "BlackPlastic", sides=16, edge=0.02)
    for x in (-0.52, 0.26):
        k.rod((x - 0.03, ty, hz - 0.02), (x + 0.03, ty, hz - 0.02), 0.1, "Chrome", sides=16, edge=0.012)
    for s in (-1, 1):
        k.ball((s * (reach + 0.1), ty, hz - 0.02), 0.075, "Chrome", sides=12)
        k.plate([(-0.09, -0.06), (0.09, -0.06), (0.05, abs(ty - hy) - 0.1), (-0.05, abs(ty - hy) - 0.1)], 0.05, housing,
                (s * (reach + 0.1), ty, hz - 0.075), u=(1, 0, 0), v=(0, toward, 0))
    for x, y, z in list(links) + list(shocks):
        for dx in (-0.075, 0.075):
            k.plate(_bracket((hy, tz), tube, (y, z)), 0.03, housing, (x + dx, 0, 0), u="Y", v="Z", bevel=0)
    parts.append(k)
    return model.node(name, parts, origin=hub)
