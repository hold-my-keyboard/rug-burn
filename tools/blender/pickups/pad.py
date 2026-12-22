# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The pad under a pickup: a coat button. `Ring_0`..`Ring_11` are the lights around its middle, clockwise seen from
above; the game tints them like the pickup and lights them one after the other while it comes back."""

import toymodel as rm
import toyparts as rp

NAVY = "#22324a"
THREAD = "#efe3c6"
SEGMENTS = 12


def button():
    r = 2.6
    face = [(0, -0.02), (r - 0.10, -0.02), (r, 0.03), (r - 0.03, 0.115), (r - 0.22, 0.165), (r - 0.42, 0.15), (r - 0.50, 0.10), (r - 0.52, 0.075), (r - 0.93, 0.075), (r - 0.95, 0.10), (r - 1.05, 0.125), (r - 1.30, 0.115), (0.80, 0.07), (0, 0.06)]
    rounds = [0, 0.03, 0.05, 0.05, 0.08, 0.05, 0.02, 0, 0, 0.02, 0.05, 0.1, 0.1, 0]
    body = rp.lathe(face, "ColorPlastic", NAVY, 64, rounds, 2)
    parts = [body]
    # Fine turned grooves on the outer rim, four holes and the thread through them.
    for radius, height in ((r - 0.30, 0.1605), (r - 1.13, 0.1205)):
        parts.append(rp.ring(radius, 0.012, "ColorPlastic", "#3d5478", 56, 4, at=(0, 0, height), flat=0.7))
    spots = [(0.34, 0.34), (-0.34, 0.34), (-0.34, -0.34), (0.34, -0.34)]
    for x, y in spots:
        parts.append(rp.disc(0.175, 0.02, "InteriorDark", None, 20, 0, at=(x, y, 0.062)))
        parts.append(rp.ring(0.185, 0.03, "ColorPlastic", NAVY, 22, 6, at=(x, y, 0.066), flat=0.8))
    for a, b in ((0, 2), (1, 3)):
        (x0, y0), (x1, y1) = spots[a], spots[b]
        for k in (-1, 0, 1):
            dx, dy = 0.055 * k * (1 if a else -1), 0.055 * k
            lift = 0.05 if a else 0.0
            path = [(x0 + dx, y0 + dy, 0.03), (x0 * 0.82 + dx, y0 * 0.82 + dy, 0.105 + lift * 0.4), (dx, dy, 0.115 + lift), (x1 * 0.82 + dx, y1 * 0.82 + dy, 0.105 + lift * 0.4), (x1 + dx, y1 + dy, 0.03)]
            parts.append(rp.hose(path, 0.034, "Canvas", THREAD, 6, 3))
    return parts


rm.tk.start()
rm.part("Base", button())
for n in range(SEGMENTS):
    a = 90 - 360 / SEGMENTS * n
    glow = rp.arc_bar(1.72, 2.02, 0.06, 0.105, a - 11.6, a + 11.6, "ColorGlow", "#ffffff", 6)
    rm.part(f"Ring_{n}", [glow])
rm.finish("pickups/pad", {"front": (150, 30, 1.0), "top": (180, 75, 1.0), "low": (120, 9, 1.0)})
