# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The Dustmite's air-cooled flat four: finned barrels, fan shroud, two carburettors, a stinger exhaust, fuel tank."""

import numpy as np

import buggy_kit as bk
from buggy_kit import curves as C
from buggy_kit import hardware as H

from . import dims as D

BARRELS = (-1.555, -1.755)
HEAD_X = 0.40
SHROUD = (-1.60, -1.775)  # front and back face
PLUG_WIRE = "#e8641c"


def case(m):
    """Crankcase and gearbox, one ribbed casting along the middle."""
    d = bk.detail()

    def ring(y, half, low, high, r=0.05):
        return [(x, y, z) for x, z in C.rounded([(-half, low), (half, low), (half * 0.92, high), (-half * 0.92, high)], r, np.pi / 2 / max(1, 4 - d.level) + 1e-6)]

    m.loft([ring(D.ENGINE_BACK, 0.13, 0.82, 1.06), ring(D.ENGINE_BACK + 0.03, 0.165, 0.785, 1.10), ring(-1.52, 0.17, 0.78, 1.105), ring(-1.485, 0.15, 0.785, 1.09)], "ZincAlloy")
    m.loft([ring(-1.49, 0.165, 0.74, 1.03), ring(-1.40, 0.15, 0.73, 0.98), ring(-1.28, 0.105, 0.75, 0.92), ring(-1.14, 0.085, 0.765, 0.89), ring(-1.10, 0.07, 0.78, 0.875)], "ZincAlloy")
    if d.trinkets:
        # Ribs of the gearbox and the sump, bell housing bolts, side covers for the shafts.
        for y in (-1.40, -1.34, -1.28, -1.22):
            half = float(np.interp(y, (-1.40, -1.28, -1.14), (0.158, 0.113, 0.092)))
            low = float(np.interp(y, (-1.40, -1.28, -1.14), (0.722, 0.742, 0.757)))
            m.box((half * 2, 0.024, 0.15), (0, y, low + 0.085), "ZincAlloy", round=0.01)
        for x in np.linspace(-0.12, 0.12, 5):
            m.box((0.022, 0.30, 0.05), (x, -1.67, 0.775), "ZincAlloy", round=0.008)
        for a in np.linspace(0.3, np.pi - 0.3, 5):
            H.bolt(m, (0.15 * np.cos(a), -1.478, 0.93 + 0.13 * np.sin(a)), (0, 1, 0), 0.04, washer=False)
        m.lathe([(0.045, 0), (0.045, 0.02), (0.03, 0.026)], (0, -1.62, 0.752), (0, 0, -1), "BrushedSteel", sides=6)
    for s in (-1, 1):
        m.lathe([(0.125, 0), (0.125, 0.03), (0.105, 0.05), (0.09, 0.055)], (s * 0.13, -1.45, 0.81), (s, 0, 0), "ZincAlloy")
    # Mounts on the frame.
    for s in (-1, 1):
        m.box((0.27, 0.09, 0.035), (s * 0.285, -1.64, 0.775), "TrimPaint", round=0.01)
        m.lathe([(0.04, 0), (0.045, 0.012), (0.045, 0.028), (0.04, 0.04)], (s * 0.20, -1.64, 0.79), slot="BlackPlastic")


def barrels(m):
    d = bk.detail()
    for s in (-1, 1):
        for y in BARRELS:
            m.rod((s * 0.15, y, D.CRANK_Z), (s * HEAD_X, y, D.CRANK_Z), 0.058, "ZincAlloy")
            outline = C.rounded([(-0.088, -0.085), (0.088, -0.085), (0.088, 0.085), (-0.088, 0.085)], 0.045, np.pi / 2 / (4 if d.level == 0 else 2) + 1e-6)
            H.fins(m, (s * 0.200, y, D.CRANK_Z), (s * 0.374, y, D.CRANK_Z), 4, outline, 0.031, "ZincAlloy", up=(0, 0, 1))
        middle = sum(BARRELS) / 2
        m.box((0.05, 0.40, 0.20), (s * (HEAD_X + 0.02), middle, D.CRANK_Z), "ZincAlloy", round=0.018)
        if d.level < 2:
            for z in (-0.06, 0.0, 0.06):
                m.box((0.035, 0.43, 0.018), (s * (HEAD_X + 0.02), middle, D.CRANK_Z + z), "ZincAlloy", round=0.006)
        # Rocker cover with a pressed bead and a spring clip.
        m.box((0.075, 0.36, 0.15), (s * (HEAD_X + 0.075), middle, D.CRANK_Z), "Chrome", round=0.032)
        if d.trinkets:
            m.box((0.014, 0.24, 0.035), (s * (HEAD_X + 0.112), middle, D.CRANK_Z), "Chrome", round=0.006)
            clip = [(s * (HEAD_X + 0.035), middle + 0.02 * k, D.CRANK_Z + 0.082 * k) for k in (-1, 1)]
            m.tube([clip[0], (s * (HEAD_X + 0.122), middle - 0.05, D.CRANK_Z - 0.05), (s * (HEAD_X + 0.122), middle + 0.05, D.CRANK_Z + 0.05), clip[1]], 0.0095, "BrushedSteel", bend=0.02, sides=6)


def shroud(m):
    """The fan housing: a bright pressed drum on two shoulders that blow down on the barrels."""
    d = bk.detail()
    front, back = SHROUD
    r, z = 0.18, D.FAN_Z
    arc = [(r * np.cos(a), z + r * np.sin(a)) for a in np.linspace(-0.25, np.pi + 0.25, 30 if d.level == 0 else 14 if d.level == 1 else 8)]
    outline = [*arc, (-0.25, z - 0.085), (-0.335, z - 0.13), (-0.345, 1.065), (0.345, 1.065), (0.335, z - 0.13), (0.25, z - 0.085)]
    hole = C.circle(0.142, 36 if d.level == 0 else 14, (0, z))
    m.plate(outline, front - back, bk.front_plane((front + back) / 2), "Chrome", holes=[hole], edge=0.022, angle=50)
    m.lathe([(0.145, 0), (0.145, 0.03)], (0, front - 0.015, z), (0, -1, 0), "BlackPlastic")
    # Rolled lip around the air intake with a guard of rings and struts.
    m.ring((0, back, z), (0, 1, 0), 0.146, 0.012, "Chrome")
    if d.level < 2:
        m.ring((0, back - 0.012, z), (0, 1, 0), 0.085, 0.0085, "BrushedSteel")
        for k in range(3):
            a = C.TAU * k / 3 + 0.5
            m.rod((np.cos(a) * 0.05, back - 0.012, z + np.sin(a) * 0.05), (np.cos(a) * 0.15, back - 0.004, z + np.sin(a) * 0.15), 0.0085, "BrushedSteel", sides=6)
        for s in (-1, 1):
            H.cross_screw(m, (s * 0.29, back, 1.10), (0, -1, 0), 0.024)
    # Generator in front of the drum.
    m.lathe([(0.05, 0), (0.078, 0.012), (0.078, 0.13), (0.06, 0.15)], (0, front - 0.005, z), (0, 1, 0), "Gunmetal")
    m.box((0.12, 0.10, 0.07), (0, front + 0.07, z - 0.10), "ZincAlloy", round=0.012)


def fan(m):
    """Turns with the engine: blades, hub and the upper pulley."""
    d = bk.detail()
    back = SHROUD[1]
    z = D.FAN_Z
    m.lathe([(0.05, 0), (0.05, 0.10), (0.03, 0.115)], (0, back + 0.13, z), (0, -1, 0), "Gunmetal")
    blade = C.rounded([(0.04, -0.028), (0.133, -0.036), (0.133, 0.036), (0.04, 0.028)], 0.008) if d.level < 2 else [(0.04, -0.028), (0.133, -0.036), (0.133, 0.036), (0.04, 0.028)]
    for k in range(9 if d.level < 2 else 5):
        turn = bk.axis_matrix((0, back + 0.075, z), (0, -1, 0)) @ bk.place(rz=360 * k / (9 if d.level < 2 else 5)) @ bk.place(rx=38)
        m.plate(blade, 0.012, turn, "ZincAlloy", edge=0)
    m.rod((0, back + 0.02, z), (0, D.PULLEY_Y, z), 0.018, "BrushedSteel")
    pulley(m, z, 0.062)


def crank_pulley(m):
    pulley(m, D.CRANK_Z, 0.088)
    if bk.detail().level < 2:
        for k in range(5):
            a = C.TAU * k / 5
            m.lathe([(0.012, 0), (0.012, 0.012)], (0.052 * np.cos(a), D.PULLEY_Y - 0.02, D.CRANK_Z + 0.052 * np.sin(a)), (0, -1, 0), "InteriorDark", sides=8)


def pulley(m, z, r):
    m.lathe([(0, -0.022), (r, -0.022), (r * 1.08, -0.018), (r * 0.9, 0.0), (r * 1.08, 0.018), (r, 0.022), (r * 0.55, 0.022), (r * 0.5, 0.014), (r * 0.3, 0.014), (r * 0.3, 0.03), (0, 0.03)],
            (0, D.PULLEY_Y, z), (0, -1, 0), "BrushedSteel", angle=30)


def belt(m):
    """The fan belt around both pulleys."""
    d = bk.detail()
    low, high, a, b = D.CRANK_Z, D.FAN_Z, 0.086, 0.060
    lean = np.arcsin((a - b) / (high - low))
    steps = (12, 6, 4, 3)[d.level]
    path = [(b * np.cos(t), D.PULLEY_Y, high + b * np.sin(t)) for t in np.linspace(lean, np.pi - lean, steps)]
    path += [(a * np.cos(t), D.PULLEY_Y, low + a * np.sin(t)) for t in np.linspace(np.pi - lean, C.TAU + lean, steps + 2)]
    m.sweep([(-0.010, -0.013), (0.010, -0.017), (0.010, 0.017), (-0.010, 0.013)], path, "TireRubber", closed=True, up=(1, 0, 0))
    m.lathe([(0.10, 0), (0.115, 0.02), (0.115, 0.04)], (0, D.ENGINE_BACK + 0.03, low), (0, -1, 0), "ZincAlloy")
    m.rod((0, D.ENGINE_BACK, low), (0, D.PULLEY_Y, low), 0.03, "BrushedSteel")


def carburettors(m):
    d = bk.detail()
    y = sum(BARRELS) / 2
    for s in (-1, 1):
        x = s * 0.295
        m.tube([(s * (HEAD_X + 0.015), y, D.CRANK_Z + 0.08), (s * (HEAD_X + 0.005), y, 1.10), (x, y, 1.12), (x, y, 1.175)], 0.036, "ZincAlloy", bend=0.05)
        m.lathe([(0.056, 0), (0.056, 0.014), (0.045, 0.02)], (x, y, 1.165), slot="BrushedSteel")
        m.box((0.085, 0.105, 0.07), (x, y, 1.215), "ZincAlloy", round=0.014)
        if d.trinkets:
            m.lathe([(0.026, 0), (0.026, 0.035), (0.02, 0.04)], (x + s * 0.0, y - 0.05, 1.215), (0, -1, 0), "ZincAlloy")
            m.rod((x - 0.05, y + 0.03, 1.225), (x + 0.05, y + 0.03, 1.225), 0.0095, "Copper")
            H.hose(m, [(x, y + 0.05, 1.20), (x * 0.9, y + 0.14, 1.19), (x * 0.5, y + 0.30, 1.16), (0.1 * s, y + 0.42, 1.14)], 0.012, "BlackPlastic")
        # Pancake air filter: bright lids, pleated paper between them.
        n = 40 if d.level == 0 else 14
        pleats = [(0.088 - 0.007 * (k % 2)) * np.array([np.cos(C.TAU * k / n), np.sin(C.TAU * k / n)]) for k in range(n)]
        m.plate(pleats, 0.055, bk.place((x, y, 1.285)), "ColorPlastic", D.RUBBER_CAP, edge=0, angle=30 if d.level == 0 else 47)
        m.lathe([(0.0, 0), (0.095, 0), (0.095, 0.012), (0.08, 0.016), (0, 0.016)], (x, y, 1.243), slot="Chrome")
        m.lathe([(0.095, 0), (0.095, 0.008), (0.075, 0.02), (0.02, 0.022), (0.016, 0.04), (0, 0.042)], (x, y, 1.312), slot="Chrome")


def ignition(m):
    d = bk.detail()
    if not d.trinkets:
        return
    base = np.array([0.10, -1.835, 1.06])
    m.lathe([(0.03, 0), (0.03, 0.05), (0.042, 0.055), (0.042, 0.085)], base, slot="ZincAlloy")
    m.lathe([(0.044, 0), (0.042, 0.03), (0.028, 0.042)], base + (0, 0, 0.085), slot="ColorPlastic", color="#7a2a1c")
    for k, (s, y) in enumerate([(-1, BARRELS[0]), (1, BARRELS[0]), (-1, BARRELS[1]), (1, BARRELS[1])]):
        a = C.TAU * k / 4 + 0.6
        top = base + (0.026 * np.cos(a), 0.026 * np.sin(a), 0.12)
        plug = np.array([s * (HEAD_X - 0.015), y - 0.045, D.CRANK_Z + 0.105])
        H.hose(m, [top, top + (0.01 * s, 0, 0.035), (s * 0.20, -1.835 - 0.015 * (k // 2), 1.165 - 0.02 * (k // 2)), plug + (-s * 0.035, -0.01, 0.055), plug], 0.0105, "ColorPlastic", PLUG_WIRE, 6)
        m.rod(plug + (0, 0, -0.03), plug + (0, 0, 0.022), 0.017, "BlackPlastic")


def exhaust_headers(m):
    """Four pipes that meet behind the engine. The tail pipe is a node of its own, so that it can shake."""
    d = bk.detail()
    slot = "BrushedSteel"
    end = np.array([0.285, -2.055, 0.735])
    for k, y in enumerate(BARRELS):
        drop = 0.70 - 0.045 * k
        right = [(HEAD_X + 0.03, y, 0.865), (HEAD_X + 0.045, y, drop), (0.41, -1.92, drop), (0.33 - 0.03 * k, -2.05, 0.735 - 0.02 * k)]
        left = [(-HEAD_X - 0.03, y, 0.865), (-HEAD_X - 0.045, y, drop), (-0.40, -1.96 - 0.03 * k, drop), (-0.18, -2.06, 0.70 - 0.035 * k), (0.20, -2.06, 0.725 - 0.03 * k)]
        for path in (right, left):
            m.tube(path, 0.033, slot, bend=0.1, ends=(None, None))
        for s in (-1, 1):
            m.plate(C.rounded([(-0.058, 0), (0, -0.045), (0.058, 0), (0, 0.045)], [0.014, 0.04, 0.014, 0.04]), 0.022, bk.place((s * (HEAD_X + 0.03), y, 0.845), rz=90), slot, edge=0.006)
    m.lathe([(0.06, 0), (0.066, 0.012), (0.066, 0.075), (0.05, 0.10)], end - (0.07, 0, 0.012), (1, 0, 0.1), slot)
    if d.trinkets:
        H.clamp(m, end + (0.03, 0, 0.002), (1, -0.4, 0.3), 0.054, 0.035)


def stinger(m):
    """The megaphone tail pipe. Its mouth is where the shell table wants the exhaust."""
    d = bk.detail()
    tip = np.array(D.EXHAUST)
    # Below the rear guard outwards, then up between the tail lamp and the tyre.
    path = C.bent([(0.29, -2.05, 0.735), (0.50, -2.09, 0.68), (0.67, -2.13, 0.73), tip], 0.07, d.bend)
    share = C.lengths(path) / C.lengths(path)[-1]
    radii = 0.042 + 0.040 * share**1.4
    way = C.unit(path[-1] - path[-2])
    r = float(radii[-1])
    # The pipe is solid up to the bore; the mouth is a hollow sleeve over its end, burnt dark inside.
    deep = 0.13
    m.pipe(np.concatenate([path[:-1], [tip - way * deep]]), radii, "Chrome", ends=(None, None))
    round_ = (26, 14, 8, 6)[d.level]
    m.lathe([(r * 0.82, -deep - 0.01), (r * 0.84, 0.010), (r * 0.90, 0.022), (r * 1.06, 0.022), (r * 1.11, 0.010), (r * 1.10, -0.006), (r * 1.0, -0.014), (r * 0.99, -deep - 0.01)], tip, way, "Chrome", closed=True, sides=round_)
    m.lathe([(r * 0.70, -deep - 0.005), (r * 0.79, -deep - 0.005), (r * 0.81, -0.012), (r * 0.835, -0.012), (r * 0.835, -deep - 0.02), (r * 0.70, -deep - 0.02)], tip, way, "HotMetal", closed=True, sides=round_)
    m.lathe([(r * 0.75, 0), (r * 0.75, 0.012)], tip - way * (deep + 0.004), way, "InteriorDark", sides=round_)
    if d.trinkets:
        # The hanger, up to the end of the frame.
        m.rod((0.47, -2.085, 0.69), (0.37, -2.02, 0.81), 0.0165, "BrushedSteel")


def tank(m):
    """A spun aluminium fuel tank behind the seat, held by two straps."""
    d = bk.detail()
    y, z, r = -1.075, 1.10, 0.145
    m.lathe([(0, 0), (r * 0.55, 0.006), (r * 0.9, 0.03), (r, 0.075), (r, 0.605), (r * 0.9, 0.65), (r * 0.55, 0.674), (0, 0.68)], (-0.34, y, z), (1, 0, 0), "BrushedSteel", angle=60)
    for x in (-0.19, 0.19):
        m.lathe([(r + 0.001, -0.026), (r + 0.014, -0.022), (r + 0.014, 0.022), (r + 0.001, 0.026)], (x, y, z), (1, 0, 0), "BlackPlastic", closed=True)
        m.tube([(x, y + 0.02, z - r - 0.01), (x, y + 0.05, 0.80), (x, -0.89, 0.725)], 0.024, "TrimPaint", bend=0.05)
    if d.trinkets:
        m.lathe([(0.055, -0.02), (0.055, 0.02), (0.045, 0.026)], (0.0, y, z + r), slot="BrushedSteel")
        m.plate(H.knurl(0.048, 12, 0.005) if d.level == 0 else C.circle(0.046, 10), 0.03, bk.place((0, y, z + r + 0.036)), "ColorPlastic", D.RUBBER_CAP, edge=0.005)
        H.hose(m, [(0.24, y, z - r + 0.01), (0.25, y - 0.02, 0.88), (0.18, -1.22, 1.04), (0.12, -1.36, 1.12), (0.03, -1.40, 1.15)], 0.015, "BlackPlastic")
        m.lathe([(0.03, 0), (0.034, 0.008), (0.034, 0.075), (0.03, 0.083)], (0.16, -1.25, 1.055), (-0.3, -1, 0.5), "ColorPlastic", "#d8d2c2")


def engine(m):
    case(m)
    barrels(m)
    shroud(m)
    belt(m)
    carburettors(m)
    ignition(m)
    exhaust_headers(m)
    tank(m)
