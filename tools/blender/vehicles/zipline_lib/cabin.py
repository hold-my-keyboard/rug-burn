# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""What shows through the Zipline's windows: a moulded tray, as in every RC body, with a bucket seat, the team's
driver from the waist up, a dash, a hoop that braces the gun ring, and the fuel bottle of the rocket."""

import numpy as np

import buggy_kit as bk
import driver
from buggy_kit import cockpit
from buggy_kit import curves as C
from buggy_kit import hardware as H

from . import dims as D
from .shell import SKIN

DECK = 0.872  # middle of the tray, just above battery and servo
HIP = np.array([0.0, 0.250, 0.900])
SIZE, LEAN = 0.60, 14.0  # of the shared driver; the helmet stays clear of the plate under the gun ring
WHEEL, WHEEL_R = np.array([0.0, 0.590, 1.235]), 0.112
TILT, RISE = C.unit((0, -0.85, 0.53)), np.array([0.0, 0.53, 0.85])  # towards the driver, and up along the rim
SUIT, GLOVE = f"ColorPlastic{D.LABEL}", "ColorPlastic#25272d"
HOOP_Y = -0.060
BOTTLE = np.array([0.0, -0.650, 1.150])

# The seat's back: height, middle, half width, and how far the sides wrap around the driver.
SEAT = [
    (0.86, 0.150, 0.185, 0.13), (0.95, 0.135, 0.200, 0.13), (1.08, 0.100, 0.202, 0.12), (1.20, 0.068, 0.212, 0.10), (1.285, 0.045, 0.200, 0.075),
    (1.335, 0.030, 0.150, 0.050), (1.42, 0.006, 0.150, 0.065), (1.53, -0.020, 0.146, 0.065), (1.585, -0.030, 0.105, 0.035),
]


def seat(m):
    """One moulded shell, open to the front, with a wrapped head rest."""
    rings = []
    for z, y, w, wrap in SEAT[:: (1, 1, 2)[bk.detail().level]]:
        outer = [(-w, wrap), (-w * 1.03, wrap * 0.3), (-w * 0.84, -0.052), (-w * 0.4, -0.068), (w * 0.4, -0.068), (w * 0.84, -0.052), (w * 1.03, wrap * 0.3), (w, wrap)]
        inner = [(w - 0.03, wrap), (w - 0.034, wrap * 0.3), (w * 0.72, -0.012), (w * 0.35, -0.030), (-w * 0.35, -0.030), (-w * 0.72, -0.012), (-w + 0.034, wrap * 0.3), (-w + 0.03, wrap)]
        rings.append([(x, y + dy, z) for x, dy in outer + inner])
    m.loft(rings, "ColorPlastic", D.SPRING, angle=70)


def figure(m):
    """The driver whom all shells share, hands on the wheel. Far away a helmet on a pair of shoulders is enough."""
    d = bk.detail()
    if d.level > 1:
        up = (0, -0.24, 0.97)
        m.lathe([(0.10, 0.0), (0.145, 0.36), (0.055, 0.45)], HIP, up, "ColorPlastic", D.LABEL, sides=6)
        m.lathe([(0.07, -0.10), (0.135, -0.03), (0.135, 0.05), (0.07, 0.13), (0, 0.147)], HIP + (0, -0.107, 0.562), up, "TrimPaint", sides=8)
        return
    a = np.radians(12)
    hands = [WHEEL + np.array([s * WHEEL_R * np.cos(a), 0, 0]) + RISE * WHEEL_R * np.sin(a) for s in (-1, 1)]
    for slot, points, faces in driver.figure(hip=HIP, hands=hands, grip=RISE, size=SIZE, lean=LEAN, suit=SUIT, glove=GLOVE, stripe=GLOVE, belts=d.level == 0):
        # What is smaller than a visor hinge does not show at the second level.
        if d.level == 1 and np.ptp(np.array(points), axis=0).max() < 0.07:
            continue
        kind, _, color = slot.partition("#")
        m.add(np.array(points), faces, kind, f"#{color}" if color else None, angle=35)


def dash(m):
    """A crowned dash that ends under the screen, two instruments, a row of switches, wheel and column."""
    d = bk.detail()
    outline = C.rounded([(0.695, 1.13), (0.83, 1.13), (0.83, 1.292), (0.775, 1.328), (0.695, 1.318)], [0, 0, 0.02, 0.03, 0.02], 0.6)
    rows = [(-0.475, 0.75, 0.94), (-0.455, 1.0, 1.0), (0.455, 1.0, 1.0), (0.475, 0.75, 0.94)]
    m.loft([[(x, 0.762 + (y - 0.762) * deep, 1.13 + (z - 1.13) * high) for y, z in outline] for x, deep, high in rows], "BlackPlastic")
    # A glare shield over the instruments.
    m.box((0.40, 0.075, 0.022), (0, 0.675, 1.336), "BlackPlastic", round=0.008)
    if d.level > 1:
        return
    cockpit.steering_wheel(m, WHEEL, TILT, WHEEL_R, D.RED, D.SPRING)
    m.rod(WHEEL - TILT * 0.02, WHEEL - TILT * 0.15, 0.019, "BrushedSteel")
    for s, turn in ((-1, 70), (1, 15)):
        cockpit.gauge(m, (s * 0.115, 0.694, 1.262), 0.062, turn, D.LABEL, D.RED)
    if d.level == 0:
        for k in range(5):
            at = np.array([0.245 + 0.042 * k, 0.694, 1.255])
            m.lathe([(0.015, 0), (0.015, 0.007), (0.010, 0.010)], at, (0, -1, 0), "Chrome", sides=8)
            m.rod(at, at + (0, -0.036, 0.014 if k % 2 else -0.014), 0.0075, "Chrome", radius2=0.009, sides=6)


def hoop(m):
    """A main hoop with a diagonal behind the seat, and two bars that follow the screen pillars down to the tray."""
    def inside(x, y, gap=0.075):
        at, out = SKIN.above(x, y)
        return np.asarray(at) - np.asarray(out) * gap

    sides = (10, 6, 4)[bk.detail().level]
    post = [(0.495, HOOP_Y, DECK), (0.495, HOOP_Y, 1.30), (0.385, HOOP_Y, 1.672)]
    m.tube(post + [(-x, y, z) for x, y, z in reversed(post)], 0.026, "TrimPaint", bend=0.09, sides=sides, ends=(None, None))
    m.tube([(-0.470, HOOP_Y - 0.02, 1.02), (0.400, HOOP_Y - 0.02, 1.610)], 0.021, "TrimPaint", sides=sides, ends=(None, None))
    if bk.detail().level < 2:
        for s in (-1, 1):
            m.tube([(s * 0.385, HOOP_Y, 1.672), inside(s * 0.400, 0.26), inside(s * 0.440, 0.52), inside(s * 0.462, 0.745), (s * 0.475, 0.80, DECK)], 0.023, "TrimPaint", bend=0.08, sides=sides, ends=(None, None))


def bottle(m):
    """The fuel for the rocket: a red pressure bottle across the car on two saddles, with a hose to the back."""
    d = bk.detail()
    r, half = 0.112, 0.235
    shape = [(0.030, -half - 0.075), (0.070, -half - 0.055), (r, -half + 0.015), (r, half - 0.015), (0.070, half + 0.055), (0.030, half + 0.075)]
    m.lathe(shape, BOTTLE, (1, 0, 0), "ColorPlastic", D.RED, angle=60)
    if d.level > 1:
        return
    m.lathe([(r + 0.0005, -0.075), (r + 0.004, -0.072), (r + 0.004, 0.072), (r + 0.0005, 0.075)], BOTTLE, (1, 0, 0), "ColorPlastic", D.LABEL, closed=True)
    valve = BOTTLE + (half + 0.070, 0, 0)
    m.lathe([(0.032, 0), (0.032, 0.022), (0.020, 0.030), (0.020, 0.050), (0, 0.052)], valve, (1, 0, 0), "Chrome")
    for s in (-1, 1):
        at = BOTTLE + (s * 0.145, 0, 0)
        H.clamp(m, at, (1, 0, 0), r, 0.036)
        m.box((0.045, 0.17, 0.19), at - (0, 0, 0.195), "BlackPlastic", round=0.012)
    if d.trinkets:
        H.hose(m, [valve + (0.034, 0, 0), valve + (0.060, -0.06, -0.02), valve + (0.03, -0.17, -0.11), valve + (-0.06, -0.25, -0.24)], 0.016, "ColorPlastic", D.WIRES[1])


def tray(m):
    """The floor of the insert with its ribs, rounded like the shell around it."""
    d = bk.detail()
    outline = C.rounded([(-0.50, -0.93), (0.50, -0.93), (0.535, -0.60), (0.535, 0.60), (0.50, 0.835), (-0.50, 0.835), (-0.535, 0.60), (-0.535, -0.60)], 0.05)
    m.plate(outline, 0.03, bk.place((0, 0, DECK)), "InteriorDark", edge=0)
    if d.level == 0:
        for k in range(5):
            for s in (-1, 1):
                m.box((0.17, 0.022, 0.018), (s * 0.375, 0.24 + 0.075 * k, DECK + 0.020), "InteriorDark", round=0)


def interior(m):
    if bk.detail().level > 2:
        return
    tray(m)
    seat(m)
    figure(m)
    dash(m)
    hoop(m)
    bottle(m)
