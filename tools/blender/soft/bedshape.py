# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The landscape of the made bed: where the hills, the valley, the pillows and the slide are.

Shared by the collision shape and the cloth simulation (the quilt settles over this shape), so the
level design lives in one place. Bed-local axes: +X east (the room side), +Y north (headboard),
z = 0 is the floor. Numbers follow `BED` in arena_bedroom/src/plan.rs.
"""

import numpy as np

import softlib as sl

BED_HX, BED_HY = 55.0, 106.0  # half size of the whole bed
MAT_HX, MAT_HY = 49.5, 98.5  # half size of the mattress
MAT_Z0, MAT_Z1 = 27.5, 47.5  # it lies on the slats
QUILT_T = 3.2  # thickness of the quilt
BASE = 51.4  # the quilt where nothing is under it

# x, y, height, reach x, reach y, turn. Slope of a hill is at most 0.86 * height / reach.
HILLS = [
    (-31.0, -60.0, 8.5, 17.0, 27.0, 0.15),
    (-32.0, -6.0, 7.0, 15.0, 19.0, -0.2),
    (-30.0, 33.0, 4.5, 13.0, 12.0, 0.0),
    (33.0, -8.0, 8.5, 16.0, 21.0, 0.2),
    (32.0, 34.0, 5.0, 14.0, 13.0, -0.3),
    (4.0, -66.0, 3.0, 11.0, 8.0, 0.3),
]

# Centre x, centre y, half width, half depth, height, turn.
PILLOWS = [
    (-25.0, 77.0, 27.0, 19.0, 12.5, 0.05),
    (25.5, 76.0, 27.0, 19.0, 11.5, -0.09),
]

# The slide: a foam mat that leans on the east edge, with the quilt's corner on top. It leaves the bed at
# 45 degrees, so it stays level until its whole width is past the edge: s = 0 is where the middle line
# crosses the edge, the last corner follows 17 further on.
SLIDE_TOP = np.array([52.0, -44.0])
SLIDE_DIR = np.array([np.sqrt(0.5), -np.sqrt(0.5)])  # south-east
SLIDE_SIDE = np.array([np.sqrt(0.5), np.sqrt(0.5)])  # to the left when driving down
SLIDE_HALF = 17.0  # half width
SLIDE_START = 8.0  # the round crest starts here
SLIDE_END = 137.0  # and here it reaches the floor
SLIDE_EASE_TOP = 26.0  # length of the crest
SLIDE_EASE_END = 18.0  # length of the soft landing


def valley_line(y):
    """x of the middle of the valley, which swings towards the slide at the south end."""
    return 5.0 * np.sin(0.045 * y + 0.4) + 9.0 * sl.smoothstep(-10.0, -60.0, y)


def hills(x, y):
    z = np.zeros_like(np.asarray(x, dtype=float))
    for cx, cy, h, rx, ry, turn in HILLS:
        c, s = np.cos(turn), np.sin(turn)
        u, v = (x - cx) * c + (y - cy) * s, -(x - cx) * s + (y - cy) * c
        z = z + h * np.exp(-((u / rx) ** 2) - (v / ry) ** 2)
    # The quilt must lie flat where it ends, or you see that nothing is under the hills.
    return z * sl.smoothstep(-49.0, -40.0, x) * sl.smoothstep(-88.0, -70.0, y)


def pillow_bulge(x, y):
    """Height of the pillows over the sheet, with flanks a car can climb."""
    z = np.zeros_like(np.asarray(x, dtype=float))
    for cx, cy, hx, hy, h, turn in PILLOWS:
        c, s = np.cos(turn), np.sin(turn)
        u, v = ((x - cx) * c + (y - cy) * s) / hx, (-(x - cx) * s + (y - cy) * c) / hy
        r = np.clip((np.abs(u) ** 2.6 + np.abs(v) ** 2.6) ** (1 / 2.6), 0.0, 1.0)
        z = np.maximum(z, h * (0.5 + 0.5 * np.cos(np.pi * r)) ** 0.8)
    return z


def bed_top(x, y):
    """Top of the made bed, without the slide."""
    x, y = np.asarray(x, dtype=float), np.asarray(y, dtype=float)
    centre = valley_line(y)
    reach = np.clip(np.abs(x - centre) / 17.0, 0.0, 1.0)
    valley = 1.3 * 0.5 * (1.0 + np.cos(np.pi * reach)) * (1.0 - sl.smoothstep(38.0, 55.0, y))
    s, t = slide_coords(x, y)
    # No hill in the way to the slide.
    way = sl.smoothstep(SLIDE_HALF + 16.0, SLIDE_HALF - 4.0, np.abs(t)) * sl.smoothstep(-44.0, -16.0, s)
    return BASE + hills(x, y) * (1.0 - way) - valley + pillow_bulge(x, y)


def slide_coords(x, y):
    """Position along the slide (0 = edge of the bed, positive = down) and across it."""
    dx, dy = np.asarray(x, dtype=float) - SLIDE_TOP[0], np.asarray(y, dtype=float) - SLIDE_TOP[1]
    return dx * SLIDE_DIR[0] + dy * SLIDE_DIR[1], dx * SLIDE_SIDE[0] + dy * SLIDE_SIDE[1]


def slide_steepness():
    """Tangent of the angle of the straight part."""
    return BASE / (SLIDE_END - SLIDE_START - 0.5 * (SLIDE_EASE_TOP + SLIDE_EASE_END))


def slide_height(s):
    """Height of the slide along its length: level, round crest, straight, soft landing on 0."""
    a, b, length = SLIDE_EASE_TOP, SLIDE_EASE_END, SLIDE_END - SLIDE_START
    u = np.clip(np.asarray(s, dtype=float) - SLIDE_START, 0.0, length)
    crest = 0.5 * u * u / a
    straight = u - 0.5 * a
    landing = length - 0.5 * a - 0.5 * b - 0.5 * (length - u) ** 2 / b
    return BASE - slide_steepness() * np.where(u < a, crest, np.where(u < length - b, straight, landing))


def on_bed(x, y):
    return (np.abs(x) <= MAT_HX + 3.0) & (np.abs(y) <= MAT_HY)


def on_slide(x, y, half=SLIDE_HALF):
    s, t = slide_coords(x, y)
    return (np.abs(t) <= half) & (s > -20.0) & (s < SLIDE_END)


def surface(x, y):
    """Drivable height of bed and slide together. Only meaningful where one of them is."""
    s, t = slide_coords(x, y)
    bed = bed_top(x, y)
    slide = sl.lerp(slide_height(s), bed, sl.smoothstep(4.0, -16.0, s))
    beside = np.where(on_bed(x, y), sl.smoothstep(SLIDE_HALF, SLIDE_HALF + 5.0, np.abs(t)), 0.0)
    return np.where(s > -20.0, sl.lerp(slide, bed, beside), bed)
