# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Forkful: side panels and bumpers, and what lies under the parts that come off."""

import numpy as np

from forkful_body import HALF
from loader_kit import *


def pannier():
    """Right-hand side part: battery door with louvres and handle at the back, step at the front."""
    x0, x1 = HALF + 0.03, 1.60
    shape = outline([(-1.02, 0.66, 0.1), (0.52, 0.66, 0.1), (0.52, 0.93, 0.08), (-0.16, 0.93, 0.1), (-0.16, 1.52, 0.14), (-1.02, 1.52, 0.14)])
    out = group(slab(shape, x0, x1, "YZ", r=0.09, r_lo=0.02).paint("BodyPaint"))
    # The door's pressed field stays plain: it is the one flat place on this car where a race number or a sticker fits.
    out += slab(rrect(0.70, 0.62, 0.09, -0.59, 1.055), x1 - 0.03, x1 + 0.016, "YZ", r=0.014).paint("BodyPaint")
    # Louvres on its slope let the battery breathe.
    for k in range(2):
        out += louvre(0.40, 0.085, 0.034).turn("Z", 90).move((x0 + x1) / 2 - 0.02 + (k - 0.5) * 0.13, -0.59, 1.518)
    out += handle(0.30, 0.075, 0.022).face((1, 0, 0), (x1 - 0.002, -0.59, 1.43), (0, 0, 1))
    if Q.fine(1):
        for y in (-0.86, -0.32):
            out += hinge(0.2, 0.03).face((0, 0, 1), ((x0 + x1) / 2 - 0.17, y, 1.515), (1, 0, 0))
        out += along(screw(0.035, 0.018), [(x1, y, z) for y in (-0.95, -0.23) for z in (0.75, 1.33)], (1, 0, 0))
    out += ribbed_mat(0.5, 0.52, 0.02).turn("Z", 90).move((x0 + x1) / 2, 0.19, 0.935)
    out += stripes(0.62, 0.15, 0.17, r=0.03).face((1, 0, 0), (x1 + 0.012, 0.16, 0.795), (0, 0, 1))
    return out


def battery():
    """The traction battery in its bay behind the side doors: cells, copper bars, cables."""
    out = group(box((1.70, 0.88, 0.10), (0, -0.55, 0.80), 0.02).paint("ZincAlloy"))
    out += box((1.60, 0.82, 0.56), (0, -0.55, 1.12), 0.03).paint("BlackPlastic")
    for s in (-1, 1):
        for k in range(3):
            y = -0.55 + (k - 1) * 0.265
            out += box((0.09, 0.235, 0.50), (s * 0.81, y, 1.12), 0.025).paint("ColorPlastic", "#2a5f9e")
            if Q.fine(1):
                for z in (1.0, 1.12, 1.24):
                    out += box((0.02, 0.19, 0.035), (s * 0.856, y, z), 0.008).paint("ColorPlastic", "#2a5f9e")
        for k, color in enumerate(("#c8281e", "#16171a", "#c8281e", "#16171a")):
            out += terminal(color).move(s * 0.74, -0.55 + (k - 1.5) * 0.2, 1.40)
        out += box((0.05, 0.22, 0.018), (s * 0.74, -0.55, 1.485), 0.005).paint("Copper")
        out += hose([(s * 0.74, -0.85, 1.47), (s * 0.80, -0.93, 1.50, 0.06), (s * 0.80, -0.96, 0.9, 0.06), (s * 0.6, -0.98, 0.8)], 0.032, 0.06, "ColorPlastic", None).paint("ColorPlastic", "#c8281e")
        # Brackets that carry the door and the step.
        for y in (-0.94, -0.20, 0.42):
            out += box((0.30, 0.07, 0.09), (s * 1.06, y, 0.75), 0.015).paint("ZincAlloy")
            out += bolt(0.034, 0.03).move(s * 1.13, y, 0.795)
        for y in (-0.94, -0.20):
            out += box((0.24, 0.06, 0.06), (s * 1.03, y, 1.42), 0.012).paint("ZincAlloy")
    return out


def hydraulics():
    """Pump, tank and valve block under the cowl hood."""
    out = group(cylinder(0.21, 0.62, (-0.30, 1.05, 1.80), "X", 0.04).paint("Gunmetal"))
    for k in range(5):
        out += ring(0.212, 0.016, (-0.50 + k * 0.1, 1.05, 1.80), "X").paint("Gunmetal")
    out += cylinder(0.13, 0.16, (0.08, 1.05, 1.80), "X", 0.03).paint("BrushedSteel")
    out += box((0.42, 0.34, 0.30), (0.42, 1.05, 1.82), 0.03).paint("ZincAlloy")
    for k in range(3):
        out += lever(0.10, ("#c8281e", "#f5b800", "#16171a")[k]).move(0.30 + k * 0.12, 1.05, 1.97)
        out += hose([(0.30 + k * 0.12, 1.20, 1.80), (0.30 + k * 0.12, 1.29, 1.80, 0.05), (0.28 + k * 0.1, 1.30, 1.45, 0.05)], 0.03, 0.05)
    out += box((1.50, 0.50, 0.08), (0, 1.05, 1.56), 0.02).paint("ZincAlloy")
    out += lathe([(0, 1.58), (0.15, 1.58, 0.02), (0.15, 1.92, 0.03), (0.05, 1.95), (0.05, 2.0, 0.01), (0, 2.0)], (-0.72, 1.02, 0)).paint("ColorPlastic", "#f1ead6")
    out += hose([(-0.72, 1.16, 1.70), (-0.60, 1.28, 1.70, 0.08), (-0.30, 1.28, 1.74, 0.08), (-0.18, 1.22, 1.78)], 0.032, 0.08)
    return out


def bumper_rear():
    """A stout bar right across the tail with hazard plates and a tow pin."""
    pts = [(x, -3.02 + 0.22 * abs(x / 1.74) ** 5, 0.70) for x in np.linspace(-1.74, 1.74, 15)]
    out = group(sweep(spline(pts, 0.12), rrect(0.13, 0.28, 0.05)).paint("BlackPlastic"))
    for s in (-1, 1):
        out += box((0.14, 0.26, 0.16), (s * 0.55, -2.85, 0.70), 0.02).paint("ZincAlloy")
        out += lathe([(0, -0.02), (0.075, -0.02), (0.075, 0.02, 0.01), (0.04, 0.05, 0.03), (0, 0.055)]).face((s * 0.8, -0.6, 0), (s * 1.71, -2.90, 0.70)).paint("TaillightLens")
        out += box((0.06, 0.16, 0.31), (s * 1.75, -2.79, 0.70), 0.05).paint("TireRubber")
    out += both(stripes(0.72, 0.19, 0.2, r=0.03).face((0.04, -1, 0), (0.90, -3.078, 0.70), (0, 0, 1)))
    # Tow jaw with its pin.
    for z in (0.62, 0.78):
        out += slab(rrect(0.26, 0.20, (0.09, 0.09, 0.02, 0.02), 0, -3.15), z - 0.022, z + 0.022, r=0.012).paint("ZincAlloy")
    out += cylinder(0.035, 0.34, (0, -3.17, 0.72), r=0.012).paint("Chrome")
    out += ring(0.055, 0.014, (0, -3.17, 0.935), "Y").paint("Chrome")
    return out


def bumper_front():
    """Corner guards in front of the wheels, joined by a tie bar under the mast."""
    out = Group()
    for s in (-1, 1):
        pts = [(s * 0.99, 2.40, 0.72), (s * 1.3, 2.40, 0.72), (s * 1.58, 2.36, 0.72), (s * 1.75, 2.25, 0.72)]
        out += sweep(spline(pts, 0.1), rrect(0.11, 0.32, 0.045)).paint("BlackPlastic")
        out += box((0.05, 0.95, 0.24), (s * 0.965, 1.9, 0.66), 0.015).paint("ZincAlloy")
        out += along(bolt(0.036, 0.03), [(s * 0.94, 2.10, z) for z in (0.60, 0.72)], (-s, 0, 0))
        out += cylinder(0.05, 0.1, (s * 1.12, 2.33, 0.72), "Y", 0.01).paint("ZincAlloy")
    out += both(stripes(0.50, 0.22, 0.2, r=0.03).face((0, 1, 0), (1.27, 2.468, 0.72), (0, 0, 1)))
    out += box((1.96, 0.3, 0.07), (0, 1.62, 0.50), 0.02).paint("ZincAlloy")
    return out
