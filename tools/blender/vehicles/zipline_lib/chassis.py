# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""What the Zipline's shell hangs on: plate, gearboxes, shock towers, electronics, lamps, gun ring."""

import numpy as np

import buggy_kit as bk
from buggy_kit import curves as C
from buggy_kit import hardware as H

from . import dims as D
from . import shell

ALLOY = ("BrushedSteel", D.ANODISED)
TOP = D.PLATE_Z + D.PLATE / 2


def plate(m):
    """The milled chassis plate with side guards, and the toy underside: rivets, ribs, raised lettering."""
    d = bk.detail()
    half = [(0.0, 2.10), (0.22, 2.10), (0.26, 1.95), (0.25, 1.35), (0.30, 1.12), (0.56, 0.86), (0.60, 0.70), (0.60, -0.72), (0.54, -0.92), (0.30, -1.18), (0.25, -1.40), (0.25, -1.80), (0.215, -1.875), (0.095, -1.90), (0.075, -2.02), (0.0, -2.02)]
    # The tail is notched, so that the motor and its cooling fins can be seen from below.
    outline = half[1:-1] + [(-x, y) for x, y in reversed(half[1:-1])]
    radii = [0.05, 0.1, 0.1, 0.15, 0.1, 0.1, 0.12, 0.12, 0.12, 0.1, 0.05, 0.03, 0.05, 0.03]
    outline = C.rounded(outline[::-1], (radii + radii[::-1])[::-1])
    holes = []
    if d.level < 2:
        # Milled windows save weight and show the battery and the electronics.
        holes = [C.rect(0.13, 0.24, 0.04, at) for at in ((-0.445, -0.235), (-0.445, 0.095), (0.455, 0.20), (0.455, -0.40))]
    m.plate(outline, D.PLATE, bk.place((0, 0, D.PLATE_Z)), "BrushedSteel", holes=holes, edge=0.012)
    if d.level < 3:
        for s in (-1, 1):
            # Raised side guards in the accent colour of the metal.
            m.sweep([(-0.02, -0.02), (0.02, -0.02), (0.02, 0.05), (-0.02, 0.05)], [(s * 0.585, y, TOP + 0.01) for y in (0.68, 0.0, -0.70)], *ALLOY, up=(0, 0, 1))
    if not d.trinkets:
        return
    under = D.PLATE_Z - D.PLATE / 2
    for y in (1.02, -1.02):
        m.lathe([(0.095, 0.0), (0.095, 0.016), (0.078, 0.022)], (0, y, under + 0.004), (0, 0, -1), "BrushedSteel", sides=26 if d.level == 0 else 12)
        m.lathe([(0.066, 0.0), (0.064, 0.022), (0.046, 0.038), (0.026, 0.042), (0.021, 0.018), (0, 0.018)], (0, y, under - 0.012), (0, 0, -1), "ZincAlloy", sides=22 if d.level == 0 else 10)
    for x, y in ((0.17, 1.52), (0.17, 1.80), (0.17, -1.48), (0.17, -1.74), (0.35, 0.18), (0.35, -0.48), (0.42, 0.66)):
        for s in (-1, 1):
            H.socket_screw(m, (s * x, y, under + 0.016), (0, 0, -1), 0.055)
    if d.level == 0:
        flip = bk.place((0, 0, under + 0.004), rx=180)
        # In the bright metal of the rivets, or nobody could read letters on a brushed plate.
        m.text("RUG BURN 1:64", 0.135, 0.05, flip @ bk.place((0.20, 0.0, 0), rz=90), "ZincAlloy")
        m.text("ZIPLINE", 0.27, 0.05, flip @ bk.place((-0.11, 0.0, 0), rz=90), "ZincAlloy")


def gearbox(m, y, tall):
    """A moulded diff housing in two halves with a finned lid, outputs and hinge pin blocks."""
    d = bk.detail()
    away = 1 if y > 0 else -1

    def ring(at, half, low, high, r=0.05):
        return [(x, at, z) for x, z in C.rounded([(-half, low), (half, low), (half, high), (-half, high)], r, np.pi / 2 / max(1, 3 - d.level) + 1e-6)]

    low = TOP - 0.01
    m.loft([ring(y - away * 0.24, 0.12, low, tall - 0.12), ring(y - away * 0.20, 0.165, low, tall - 0.05), ring(y + away * 0.02, 0.175, low, tall), ring(y + away * 0.20, 0.165, low, tall - 0.04),
            ring(y + away * 0.24, 0.13, low, tall - 0.12)], "BlackPlastic")
    if d.level < 2:
        m.box((0.40, 0.50, 0.026), (0, y, 0.755), "BlackPlastic", round=0.008)
        for s in (-1, 1):
            m.lathe([(0.095, 0), (0.095, 0.035), (0.075, 0.05), (0.06, 0.05)], (s * 0.16, y, 0.72), (s, 0, 0), "Gunmetal")
            for dy in (-0.17, 0.0, 0.17):
                H.socket_screw(m, (s * 0.183, y + dy, 0.768), (0, 0, 1), 0.042)
        for k in range(4):
            m.box((0.022, 0.34, 0.03), (-0.09 + 0.06 * k, y, tall), "BlackPlastic", round=0.007 if d.level == 0 else 0)
    # Hinge pin blocks in front of and behind the arms.
    for dy in (-0.305, 0.305):
        outline = C.rounded([(-0.29, 0.60), (0.29, 0.60), (0.315, 0.66), (0.27, 0.735), (0.10, 0.70), (-0.10, 0.70), (-0.27, 0.735), (-0.315, 0.66)], 0.02)
        holes = [C.circle(0.035, 14, (0, 0.65))] if d.level == 0 else []
        m.plate(outline, 0.05, bk.front_plane(y + dy), *ALLOY, holes=holes, edge=0.008)
        if d.bolts > 1:
            for s in (-1, 1):
                H.bolt(m, (s * 0.255, y + dy + np.sign(dy) * 0.025, 0.66), (0, np.sign(dy), 0), 0.05, washer=False)


FRONT_TOWER = [(0.0, 0.76), (0.22, 0.76), (0.37, 0.92), (0.56, 1.33), (0.585, 1.44), (0.545, 1.50), (0.455, 1.49), (0.385, 1.36), (0.27, 1.10), (0.13, 1.055), (0.0, 1.055)]
REAR_TOWER = [(0.0, 0.76), (0.22, 0.76), (0.37, 0.95), (0.56, 1.30), (0.615, 1.40), (0.575, 1.475), (0.45, 1.465), (0.36, 1.395), (0.27, 1.44), (0.0, 1.44)]


def tower(m, y, half, back):
    """A shock tower: a dark plate with lightening holes and three rows of mounting holes."""
    d = bk.detail()
    outline = half[:-1] + [(-x, z) for x, z in reversed(half[1:])] if half[0][0] == 0 else half
    radii = [0.0] + [0.05] * (len(half) - 2) + [0.0] + [0.05] * (len(half) - 2)
    outline = C.rounded([*half, *[(-x, z) for x, z in reversed(half[1:-1])]], radii)
    holes = []
    if d.level < 2:
        for s in (-1, 1):
            wedge = [(s * 0.385, 1.03), (s * 0.50, 1.28), (s * 0.42, 1.28), (s * 0.33, 1.08)]
            holes.append(C.rounded(wedge if s > 0 else wedge[::-1], 0.03))
        holes.append(C.rounded([(-0.13, 0.85), (0.13, 0.85), (0.17, 0.98), (-0.17, 0.98)], 0.03))
        if back:
            holes.append(C.rounded([(-0.23, 1.06), (0.23, 1.06), (0.18, 1.33), (-0.18, 1.33)], 0.05))
    if d.level == 0:
        for s in (-1, 1):
            holes += [C.circle(0.015, 8, (s * (0.435 + 0.048 * k), 1.335 + 0.012 * k)) for k in (1, 2)]
    m.plate(outline, 0.045, bk.front_plane(y), "Gunmetal", holes=holes, edge=0.009)
    if d.trinkets:
        for s in (-1, 1):
            H.socket_screw(m, (s * 0.15, y + 0.02, 0.81), (0, 1, 0), 0.05)
            # The stub on which the damper hangs.
            H.bolt(m, (s * 0.50, y - 0.02 if not back else y + 0.02, 1.43), (0, -1 if not back else 1, 0), 0.055)
    for s in (-1, 1):
        reach = 0.16 if back else -0.16
        m.rod((s * 0.50, y, 1.43), (s * 0.50, y - reach if back else y + reach, 1.43), 0.026, *ALLOY)


def motor(m):
    """The brushless can between its plate and the end bell, in a finned clamp, with three thick wires."""
    d = bk.detail()
    x, y, z = D.MOTOR
    r = D.MOTOR_R
    m.lathe([(0.05, 0), (r - 0.012, 0), (r, 0.012), (r, 0.40), (r - 0.012, 0.412), (0.05, 0.412)], (-0.20, y, z), (1, 0, 0), "BrushedSteel")
    m.lathe([(0.03, 0), (0.075, 0.0), (r - 0.004, 0.022), (r + 0.006, 0.03), (r + 0.006, 0.075), (r - 0.01, 0.085)], (-0.275, y, z), (1, 0, 0), "Gunmetal")
    m.rod((-0.31, y, z), (0.36, y, z), 0.021, "BrushedSteel")
    # Clamp with fins all around.
    n = 22 if d.level == 0 else 13 if d.level == 1 else 6
    for k in range(n):
        a = np.radians(-85 + 350 * k / n)
        out = np.array([0, np.cos(a), np.sin(a)])
        m.box((0.30, 0.030 if d.level < 2 else 0.05, 0.075), tuple(np.array([0.02, y, z]) + out * (r + 0.026)), *ALLOY, round=0, turn=(np.degrees(a) - 90, 0, 0))
    m.lathe([(r + 0.001, -0.15), (r + 0.016, -0.15), (r + 0.016, 0.15), (r + 0.001, 0.15)], (0.02, y, z), (1, 0, 0), *ALLOY, closed=True)
    # Mounting plate and the gears next to it.
    outline = C.rounded([(-2.09, 1.03), (-2.05, 1.20), (-1.86, 1.23), (-1.60, 1.02), (-1.56, 0.62), (-1.76, 0.60), (-1.90, 0.88)], 0.05)
    m.plate(outline[::-1], 0.045, bk.side_plane(0.232), *ALLOY, edge=0.009)
    if d.trinkets:
        for dy, dz in ((0.0, 0.085), (0.0, -0.085)):
            H.socket_screw(m, (0.254, y + dy, z + dz), (1, 0, 0), 0.045)
        m.lathe([(0.062, 0), (0.062, 0.055), (0.05, 0.065), (0, 0.065)], (0.265, y, z), (1, 0, 0), "BlackPlastic")
        for k, color in enumerate(D.WIRES):
            foot = np.array([-0.262, y - 0.055 + 0.055 * k, z + 0.055])
            m.rod(foot - (0.02, 0, 0.012), foot + (0, 0, 0.02), 0.021, "Copper")
            H.hose(m, [foot, foot + (-0.02, 0.05, 0.075), (-0.25 + 0.03 * k, -1.70, 1.165 + 0.02 * k), (-0.20 + 0.055 * k, -1.44, 1.06), (-0.18 + 0.07 * k, -1.20, 0.98), (-0.16 + 0.07 * k, -1.10, 0.93)],
                   0.023, "ColorPlastic", color)
        # Fan shroud on top of the clamp.
        frame = bk.place((0.02, y, z + r + 0.085))
        m.plate(C.rect(0.26, 0.26, 0.03), 0.05, frame, "BlackPlastic", holes=[C.circle(0.112, 28 if d.level == 0 else 12)], edge=0.008)
        m.box((0.24, 0.024, 0.02), (0.02, y, z + r + 0.068), "BlackPlastic", round=0)
        m.box((0.024, 0.24, 0.02), (0.02, y, z + r + 0.068), "BlackPlastic", round=0)


FAN = (0.02, D.MOTOR[1], D.MOTOR[2] + D.MOTOR_R + 0.09)


def fan(m):
    """Cools the motor; turns about the vertical axis."""
    d = bk.detail()
    at = np.array(FAN)
    m.lathe([(0.042, -0.018), (0.042, 0.012), (0.034, 0.02), (0, 0.02)], at, (0, 0, 1), "BlackPlastic")
    if d.level > 1:
        m.lathe([(0.10, -0.004), (0.10, 0.004)], at, (0, 0, 1), "BlackPlastic")
        return
    for k in range(7):
        turn = bk.place(at) @ bk.place(rz=360 * k / 7) @ bk.place((0.07, 0, 0), rx=32)
        m.plate([(-0.034, -0.02), (0.036, -0.03), (0.036, 0.03), (-0.034, 0.02)], 0.01, turn, "BlackPlastic", edge=0)


SPUR = (0.30, -1.715, 0.915)


def spur(m):
    """The big gear with its slipper clutch, right of the gearbox."""
    d = bk.detail()
    teeth = (34, 18, 8, 5)[d.level]
    holes = [C.circle(0.035, 12, (0.095 * np.cos(a), 0.095 * np.sin(a))) for a in C.TAU * np.arange(6) / 6] if d.level == 0 else []
    base = bk.axis_matrix(SPUR, (1, 0, 0))
    m.plate(H.knurl(0.165, teeth, 0.014) if d.level < 2 else C.circle(0.165, 10), 0.04, base, "ColorPlastic", "#ece6d6", holes=holes, edge=0, angle=30)
    m.lathe([(0.055, 0.0), (0.055, 0.04), (0.035, 0.05), (0.035, 0.09), (0.02, 0.10), (0, 0.10)], np.array(SPUR) + (0.015, 0, 0), (1, 0, 0), *ALLOY)


def electronics(m):
    """Battery in its cradle, speed controller, receiver box and steering servo."""
    d = bk.detail()
    m.box((0.29, 1.12, 0.245), (-0.365, -0.03, TOP + 0.125), "ColorPlastic", "#25272d", round=0.022)
    if d.level < 2:
        m.box((0.296, 0.62, 0.20), (-0.365, -0.06, TOP + 0.125), "ColorPlastic", D.TUBE, round=0.006)
        for y in (-0.40, 0.34):
            m.box((0.315, 0.10, 0.265), (-0.365, y, TOP + 0.128), "BlackPlastic", round=0.02)
    m.box((0.27, 0.42, 0.20), (0.37, 0.20, TOP + 0.10), "ColorPlastic", D.RED, round=0.02)
    m.box((0.27, 0.40, 0.21), (0.37, -0.40, TOP + 0.105), "BlackPlastic", round=0.025)
    m.box((0.40, 0.22, 0.27), (0.04, 0.90, TOP + 0.135), "BlackPlastic", round=0.018)
    m.rod((0, -1.36, 0.70), (0, 1.42, 0.70), 0.033, "BrushedSteel")
    if not d.trinkets:
        return
    for k in range(6):
        m.box((0.25, 0.022, 0.05), (0.37, 0.055 + 0.058 * k, TOP + 0.215), *ALLOY, round=0)
    m.box((0.285, 0.415, 0.03), (0.37, -0.40, TOP + 0.20), "ColorPlastic", "#d9dce0", round=0.01)
    for sx in (-1, 1):
        for sy in (-1, 1):
            H.cross_screw(m, (0.37 + sx * 0.11, -0.40 + sy * 0.17, TOP + 0.215), (0, 0, 1), 0.021)
    # Battery leads with a yellow plug.
    for k, color in enumerate((D.WIRES[0], "#1a1a1c")):
        x = -0.32 - 0.07 * k
        H.hose(m, [(x, 0.52, TOP + 0.17), (x, 0.64, TOP + 0.19), (-0.18, 0.72, TOP + 0.17 + 0.03 * k), (0.10, 0.60, TOP + 0.16), (0.30, 0.42, TOP + 0.12)], 0.022, "ColorPlastic", color)
    m.box((0.09, 0.11, 0.07), (-0.05, 0.68, TOP + 0.18), "ColorPlastic", D.TUBE, round=0.012)
    # Servo horn, bell cranks and the drag link of the steering.
    m.lathe([(0.045, 0), (0.045, 0.02), (0.02, 0.03)], (0.10, 1.01, TOP + 0.20), (0, 1, 0), "ZincAlloy")
    m.box((0.035, 0.026, 0.14), (0.10, 1.045, TOP + 0.24), *ALLOY, round=0.01)
    m.rod((-0.17, 1.24, 0.80), (0.17, 1.24, 0.80), 0.021, *ALLOY)
    for s in (-1, 1):
        m.rod((s * 0.15, 1.24, TOP), (s * 0.15, 1.24, 0.83), 0.032, *ALLOY)
        m.box((0.05, 0.10, 0.026), (s * 0.155, 1.275, 0.815), "BlackPlastic", round=0.008)
    m.rod((0.10, 1.05, 0.88), (-0.15, 1.24, 0.84), 0.0155, "BrushedSteel")


def posts(m):
    """Body posts, the mast under the gun ring, the ring itself and the pad for rack weapons."""
    d = bk.detail()
    for (x, y), high in zip(shell.POSTS, (1.36, 1.64)):
        for s in (-1, 1):
            m.rod((s * x, y, TOP if y < 0 else 0.86), (s * x, y, high), 0.026, "BlackPlastic", edge=0.008)
            if d.level == 0:
                for k in range(4):
                    m.lathe([(0.027, -0.005), (0.0315, 0.0), (0.027, 0.005)], (s * x, y, high - 0.13 - 0.035 * k), (0, 0, 1), "BlackPlastic")
        m.box((2 * x + 0.10, 0.08, 0.05), (0, y, 0.87 if y > 0 else 0.98), "BlackPlastic", round=0.012)
    x, y, top = D.RING
    r = D.RING_R
    for s in (-1, 1):
        for dy in (-0.27, 0.27):
            m.rod((s * 0.31, y + dy, TOP), (s * 0.31, y + dy, top - 0.13), 0.034, *ALLOY)
    m.plate(C.rect(0.76, 0.72, 0.22), 0.04, bk.place((0, y, top - 0.12)), "Gunmetal", holes=[C.circle(0.22, 20 if d.level == 0 else 8)], edge=0.008)
    m.lathe([(r - 0.125, 0.0), (r - 0.01, 0.0), (r, 0.012), (r, 0.05), (r - 0.012, 0.06), (r - 0.062, 0.06), (r - 0.066, 0.084), (r - 0.072, 0.09), (r - 0.115, 0.09), (r - 0.125, 0.08)],
            (0, y, top - 0.09), slot="BrushedSteel", closed=True)
    m.lathe([(0, 0), (r - 0.10, 0), (r - 0.10, 0.03), (0, 0.03)], (0, y, top - 0.10), slot="Gunmetal")
    for k in range(8):
        a = C.TAU * (k + 0.5) / 8
        H.socket_screw(m, (np.cos(a) * (r - 0.036), y + np.sin(a) * (r - 0.036), top - 0.03), (0, 0, 1), 0.042)
    # Rack pad on four standoffs over the rear tower.
    x, y, top = D.RACK
    slots = [C.rect(0.085, 0.24, 0.04, (sx, 0)) for sx in (-0.15, 0, 0.15)] if d.level < 2 else []
    m.plate(C.rect(0.60, 0.42, 0.06), 0.035, bk.place((x, y, top - 0.0175)), "Gunmetal", holes=slots, edge=0.009)
    for s in (-1, 1):
        m.rod((s * 0.22, D.REAR_TOWER_Y, 1.42), (s * 0.22, D.REAR_TOWER_Y, top - 0.02), 0.03, *ALLOY)
        m.tube([(s * 0.22, -1.60, top - 0.02), (s * 0.22, -1.62, 1.36), (s * 0.13, -1.66, 1.00)], 0.024, *ALLOY, bend=0.06)
        for dy in (-0.155, 0.155):
            H.bolt(m, (s * 0.245, y + dy, top), (0, 0, 1), 0.05)


def lamps(m):
    """LED eyes behind the openings of the nose, and two tail lamps on small plates."""
    d = bk.detail()
    from buggy_kit import panels as P

    for s in (-1, 1):
        ahead = lambda p, s=s: np.maximum(shell.lamp_opening(s, 0.02)(p[:, 0], p[:, 2]) - 0.02, 2.0 - p[:, 1])
        P.panel(m, shell.SKIN, 0.03, "BlackPlastic", keep=ahead, lift=-0.055, edge=0)
        m.box((0.20, 0.30, 0.07), (s * 0.33, 1.99, 0.95), "BlackPlastic", round=0.014)
        for x, z in ((0.305, 0.990), (0.430, 1.012)):
            hit = shell.SKIN.ray((s * x, 50, z), (0, -1, 0))
            at, out = hit[0], C.unit(hit[1] + np.array([0, 0.9, 0]))
            at = at - out * 0.020
            r = 0.054
            round_ = (24, 14, 8, 6)[d.level]
            m.lathe([(r * 0.93, -0.075), (r * 0.93, -0.004), (r * 1.0, 0.006), (r * 1.14, 0.0), (r * 1.14, -0.075)], at, out, "Gunmetal", closed=True, sides=round_)
            H.lamp(m, at, out, r * 0.92, 0.026, 0.048, facets=12)
        x, y, z = D.TAIL_LAMP
        outline = C.rounded([(s * x - 0.125, z - 0.05), (s * x + 0.125, z - 0.05), (s * x + 0.105 + 0.02 * s, z + 0.06), (s * x - 0.105 + 0.02 * s, z + 0.06)], 0.03)
        m.plate(outline, 0.045, bk.front_plane(y + 0.03), "BlackPlastic", edge=0.01)
        for k in (-1, 0, 1):
            at = (s * x + k * 0.066 + 0.005 * s, y + 0.008, z + 0.004)
            m.lathe([(0.026, -0.01), (0.034, -0.01), (0.034, 0.008), (0.028, 0.012)], at, (0, -1, 0), "Chrome", closed=True, sides=14 if d.level == 0 else 6)
            H.tail_lens(m, at, (0, -1, 0), 0.028)
        m.tube([(s * 0.14, -1.80, 0.90), (s * 0.34, -1.93, 0.95), (s * x, y + 0.05, z)], 0.024, *ALLOY, bend=0.08)
        if d.trinkets:
            H.hose(m, [(s * x, y + 0.05, z - 0.02), (s * 0.42, y + 0.12, z - 0.10), (s * 0.30, -1.90, 0.88), (s * 0.17, -1.72, 0.86)], 0.0155, "ColorPlastic", D.WIRES[0])


def body(m):
    plate(m)
    gearbox(m, D.GEAR_FRONT, 0.93)
    gearbox(m, D.GEAR_REAR, 0.95)
    tower(m, D.FRONT_TOWER_Y, FRONT_TOWER, False)
    tower(m, D.REAR_TOWER_Y, REAR_TOWER, True)
    motor(m)
    electronics(m)
    posts(m)
    lamps(m)
    # A bulkhead closes the cab when the nose is lost.
    m.plate(C.rounded([(-0.56, 0.86), (0.56, 0.86), (0.55, 1.10), (0.40, 1.27), (-0.40, 1.27), (-0.55, 1.10)], 0.04), 0.03, bk.front_plane(0.855), "BlackPlastic", edge=0)
