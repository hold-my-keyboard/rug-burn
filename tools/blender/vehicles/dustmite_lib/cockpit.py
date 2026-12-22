# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Seat, harness, wheel, dashboard and everything that shows when the nose is gone."""

import numpy as np

import buggy_kit as bk
from buggy_kit import cockpit
from buggy_kit import curves as C
from buggy_kit import hardware as H
from buggy_kit import panels as P

from . import dims as D
from . import driver

# The middle line of the bucket seat (y, z) from the front lip over the cushion up to the head, with half widths.
SEAT_LINE = [
    (0.200, 0.845, 0.235), (0.190, 0.905, 0.240), (0.100, 0.925, 0.250), (-0.080, 0.900, 0.258), (-0.260, 0.872, 0.262), (-0.400, 0.885, 0.262),
    (-0.485, 0.985, 0.262), (-0.530, 1.140, 0.268), (-0.570, 1.300, 0.272), (-0.605, 1.440, 0.255), (-0.632, 1.550, 0.190), (-0.655, 1.645, 0.165),
    (-0.690, 1.690, 0.155), (-0.725, 1.665, 0.150),
]
# Across the seat: share of the half width, and how far the bolster stands up.
BOLSTER = [(0.0, 0.0), (0.38, 0.0), (0.66, 0.012), (0.88, 0.065), (1.02, 0.105), (1.12, 0.095), (1.15, 0.03), (1.13, -0.05)]


def _seat_rows():
    line = np.array(SEAT_LINE)
    slope = C.unit(np.gradient(line[:, :2], axis=0))
    rows = []
    for k, (y, z, half) in enumerate(line):
        up = np.array([slope[k][1], -slope[k][0]])  # towards the driver
        flat = 0.35 if k in (0, 1, len(line) - 1, len(line) - 2) else 1.0
        rows.append([(share * half, y + up[0] * lift * flat, z + up[1] * lift * flat) for share, lift in BOLSTER])
    return rows


SEAT = P.Skin(_seat_rows(), mirror=True, inside=(0, -0.75, 0.7))


def seat(m):
    d = bk.detail()
    slots = [P.without(P.from_front(C.shape(C.rect(0.085, 0.045, 0.02, (s * 0.10, 1.47)), 0.0))) for s in (-1, 1)]
    P.panel(m, SEAT, 0.034, "BlackPlastic", keep=P.inside(*slots) if d.level < 2 else None, fine=(0.6, 0.8), edge=0.01, loose=2.0)
    # Padded inserts with stitched ribs behind the driver's back and head.
    def ribs(p):
        run = p[:, 1] * 0.75 - p[:, 2]
        return 0.008 * np.abs(np.sin(run * np.pi / 0.105))

    padded = P.Skin(_seat_rows(), mirror=True, inside=(0, -0.75, 0.7), relief=ribs if d.level == 0 else None)
    back = P.from_front(C.shape([(-0.185, 1.03), (0.185, 1.03), (0.19, 1.40), (-0.19, 1.40)], 0.05))
    head = P.from_front(C.shape(C.rect(0.23, 0.12, 0.05, (0, 1.60))))
    behind = P.half(1, -0.38, above=False)
    for field, fine in ((P.inside(back, behind), (1.0, 0.7)), (P.inside(head, behind), 0.7)):
        P.panel(m, padded, 0.03, "Leather", keep=field, lift=0.018, fine=fine)
    if d.trinkets:
        for s in (-1, 1):
            m.plate(C.rounded([(-0.25, 0.70), (0.13, 0.70), (0.08, 0.90), (-0.20, 0.90)], 0.03), 0.03, bk.side_plane(s * 0.225), "BrushedSteel", edge=0.008)
            for y in (-0.20, 0.06):
                H.bolt(m, (s * 0.243, y, 0.76), (s, 0, 0), 0.05)


def strap(m, points, width=0.07, color=D.STRAP, across=(1, 0, 0)):
    """Webbing along a smooth path; `across` is the direction of its width."""
    d = bk.detail()
    if d.level > 2:
        return
    path = C.smooth(points, (6, 3, 2)[min(d.level, 2)])
    way = C.unit(np.gradient(path, axis=0))
    wide = np.asarray(across, dtype=float)
    side = C.unit(wide - way * (way @ wide)[:, None])
    up = np.cross(way, side)
    t = 0.013
    corners = [(-width / 2, -t), (width / 2, -t), (width / 2, t), (-width / 2, t)]
    m.loft([[p + s * a + u * b for a, b in corners] for p, s, u in zip(path, side, up)], "ColorPlastic", color)


def harness(m):
    """Two shoulder straps from the hoop through the seat and over the driver's chest, and a lap belt."""
    d = bk.detail()
    for s in (-1, 1):
        strap(m, [(s * 0.125, D.HOOP_Y + 0.045, 1.44), (s * 0.110, -0.67, 1.490), (s * 0.102, -0.565, 1.480), (s * 0.100, -0.475, 1.484), (s * 0.098, -0.385, 1.447),
                  (s * 0.092, -0.326, 1.372), (s * 0.080, -0.288, 1.265), (s * 0.058, -0.256, 1.150), (s * 0.022, -0.222, 1.060)], width=0.06)
        strap(m, [(s * 0.285, -0.300, 0.87), (s * 0.236, -0.252, 1.02), (s * 0.150, -0.205, 1.104), (s * 0.052, -0.200, 1.090), (s * 0.015, -0.210, 1.060)], width=0.055, across=(0, 0.6, 1))
        if d.trinkets:
            m.box((0.088, 0.022, 0.05), (s * 0.085, -0.288, 1.30), "Chrome", round=0.008, turn=(16, 0, 0))
    m.lathe([(0.048, -0.01), (0.048, 0.022), (0.040, 0.032), (0.02, 0.032), (0.02, 0.04), (0, 0.04)], (0, -0.226, 1.062), (0, 0.97, 0.24), "Chrome")


def steering_wheel(m):
    centre, tilt = np.array([0, 0.36, 1.335]), C.unit((0, -0.80, 0.60))
    cockpit.steering_wheel(m, centre, tilt, 0.158, D.STRAP, D.SPRING)
    m.rod(centre - tilt * 0.03, (0, 0.80, 1.06), 0.024, "BrushedSteel")
    m.rod((0, 0.80, 1.06), (0, 1.35, 0.90), 0.018, "BrushedSteel")
    m.ball((0, 0.80, 1.06), 0.034, "Gunmetal")


def dashboard(m):
    d = bk.detail()
    y = 0.775
    arch = [(0.53, 1.155), *[(0.53 * np.cos(a), 1.225 + 0.175 * np.sin(a) ** 0.8) for a in np.linspace(0.12, np.pi - 0.12, 22 if d.level == 0 else 8)], (-0.53, 1.155)]
    m.plate(C.rounded(arch, 0.02), 0.035, bk.front_plane(y), "BlackPlastic", edge=0.01)
    if not d.trinkets:
        return
    face = np.array([0, y - 0.0175, 0])
    for x, z, r in ((-0.155, 1.278, 0.074), (0.155, 1.278, 0.074), (0.0, 1.318, 0.05)):
        cockpit.gauge(m, face + (x, 0, z), r, 60 if x else 20, "#ece6d6", D.STRAP)
    for k, x in enumerate((-0.36, -0.30, 0.30, 0.36)):
        at = face + (x, 0, 1.235)
        m.lathe([(0.018, 0), (0.018, 0.008), (0.012, 0.012)], at, (0, -1, 0), "Chrome")
        m.rod(at, at + (0, -0.045, 0.018 if k % 2 else -0.018), 0.0085, "Chrome", radius2=0.011)
    m.lathe([(0.02, 0), (0.02, 0.02), (0.016, 0.026)], face + (0.42, 0, 1.23), (0, -1, 0), "ColorPlastic", D.STRAP)


def floor(m):
    d = bk.detail()
    m.plate(C.rounded([(-0.40, -0.80), (0.40, -0.80), (0.40, 1.10), (0.33, 1.42), (-0.33, 1.42), (-0.40, 1.10)], 0.05), 0.035, bk.place((0, 0, 0.688)), "InteriorDark", edge=0.01)
    if d.level == 0:
        for k in range(12):
            y = 0.30 + 0.062 * k
            for s in (-1, 1):
                m.box((0.24, 0.022, 0.02), (s * 0.15, y, 0.706), "InteriorDark", round=0)
    if not d.trinkets:
        return
    # Pedals.
    for x, w in ((-0.14, 0.075), (0.0, 0.085), (0.13, 0.06)):
        m.rod((x, 0.99, 0.72), (x, 0.93, 0.86), 0.014, "BrushedSteel")
        m.box((w, 0.022, 0.1), (x, 0.92, 0.875), "Gunmetal", round=0.008, turn=(-24, 0, 0))
    # Gear lever in a rubber gaiter, and a hydraulic hand brake.
    m.lathe([(0.075, 0), (0.07, 0.015), (0.05, 0.03), (0.055, 0.042), (0.032, 0.058), (0.036, 0.07), (0.016, 0.09)], (0.315, 0.14, 0.70), slot="BlackPlastic", angle=80)
    m.tube([(0.315, 0.14, 0.74), (0.315, 0.17, 0.92), (0.30, 0.13, 1.09)], 0.016, "Chrome", bend=0.2)
    m.ball((0.30, 0.128, 1.115), 0.04, "ColorPlastic", "#ece6d6")
    m.box((0.05, 0.16, 0.07), (0.325, -0.10, 0.74), "ZincAlloy", round=0.012)
    m.tube([(0.325, -0.06, 0.76), (0.325, 0.0, 0.94)], 0.016, "Gunmetal")
    m.rod((0.325, -0.012, 0.90), (0.325, 0.022, 1.0), 0.024, "BlackPlastic", edge=0.01)


def extinguisher(m):
    d = bk.detail()
    if not d.trinkets:
        return
    a, b = np.array([-0.40, -0.70, 0.83]), np.array([-0.46, -0.66, 1.13])
    way = C.unit(b - a)
    m.lathe([(0.02, -0.012), (0.055, 0.0), (0.066, 0.03), (0.066, 0.25), (0.055, 0.285), (0.028, 0.305), (0.026, 0.325)], a, way, "ColorPlastic", D.STRAP)
    m.lathe([(0.026, 0), (0.026, 0.02), (0.014, 0.03), (0.014, 0.045)], a + way * 0.32, way, "Chrome")
    m.box((0.03, 0.08, 0.018), a + way * 0.375 + (0, 0.02, 0), "BlackPlastic", round=0.006)
    H.hose(m, [a + way * 0.345 + (0, 0.02, 0), a + way * 0.33 + (0.02, 0.075, 0), a + way * 0.24 + (0.02, 0.085, 0), a + way * 0.15 + (0.01, 0.08, 0)], 0.011)
    for share in (0.07, 0.2):
        H.clamp(m, a + way * share, way, 0.066, 0.03)


def under_nose(m):
    """What the lost nose uncovers: battery, brake cylinders, a bulkhead and a loom of wires."""
    d = bk.detail()
    m.plate(C.rounded([(-0.45, 0.72), (0.45, 0.72), (0.52, 1.13), (0.40, 1.26), (-0.40, 1.26), (-0.52, 1.13)], 0.05), 0.03, bk.front_plane(0.895), "BrushedSteel", edge=0.008)
    m.box((0.30, 0.20, 0.19), (0.02, 1.62, 0.79), "BlackPlastic", round=0.02)
    m.box((0.31, 0.21, 0.05), (0.02, 1.62, 0.90), "ColorPlastic", "#d8d2c2", round=0.014)
    if not d.trinkets:
        return
    for x, color in ((-0.08, D.WIRE_RED), (0.12, "#1c1c1e")):
        m.lathe([(0.028, 0), (0.026, 0.025), (0.016, 0.03)], (x, 1.62, 0.925), slot="Copper")
        H.hose(m, [(x, 1.62, 0.952), (x * 0.9, 1.52, 0.985), (x + 0.02, 1.30, 0.94), (x * 1.4, 1.05, 1.02), (x * 1.6, 0.91, 1.05)], 0.018, "ColorPlastic", color)
    for k in range(3):
        m.lathe([(0.02, 0), (0.02, 0.012)], (0.0 + 0.02, 1.57 + 0.05 * k, 0.925), slot="BlackPlastic", sides=10)
    # Strap over the battery.
    m.box((0.335, 0.045, 0.022), (0.02, 1.62, 0.934), "BrushedSteel", round=0.006)
    for x in (-0.16, 0.20):
        m.rod((x, 1.62, 0.70), (x, 1.62, 0.93), 0.012, "BrushedSteel")
    for x in (-0.17, -0.05):
        m.lathe([(0.03, 0), (0.034, 0.01), (0.034, 0.10), (0.026, 0.11)], (x, 0.91, 1.11), (0, 1, 0), "ZincAlloy")
        m.lathe([(0.036, 0), (0.042, 0.01), (0.042, 0.075), (0.038, 0.08)], (x, 0.965, 1.135), slot="ColorPlastic", color="#d8d2c2")
        m.lathe([(0.044, 0), (0.044, 0.025), (0.036, 0.03)], (x, 0.965, 1.212), slot="BlackPlastic")
        H.hose(m, [(x, 1.02, 1.11), (x * 0.9, 1.10, 1.08), (x * 1.6, 1.22, 0.92), (x * 2 - 0.05, 1.30, 0.78)], 0.011, "BrushedSteel")
    m.lathe([(0.07, 0), (0.085, 0.02), (0.085, 0.035), (0.03, 0.06), (0.03, 0.085)], (0.22, 0.91, 1.08), (0, 1, 0), "ColorPlastic", D.STRAP)


def interior(m):
    floor(m)
    seat(m)
    driver.figure(m)
    harness(m)
    steering_wheel(m)
    dashboard(m)
    extinguisher(m)
    under_nose(m)
