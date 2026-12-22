# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""A cap mine on the floor: the one from the magazine, twice as big. World size, the origin is on the floor under its
middle. `Beacon_0` is the red lamp in the striker."""

import ordnance
import toymodel as rm
import toyparts as rp

SIZE = 1.85

rm.tk.start()
grow = rp.Matrix.Scale(SIZE, 4)
parts = ordnance.mine("#d3221b", "#f4efe2", beacon=True)
h = ordnance.MINE_H
parts.append(rp.lathe([(0, h), (0.075, h), (0.075, h + 0.05), (0.052, h + 0.062), (0, h + 0.062)], "Brass", None, 20, [0, 0, 0.008, 0.006, 0]))
body = rm.part("Body", [rp.move(p, grow) for p in parts], angle=50)
lamp = rp.round_shape(rp.lathe([(0, h + 0.05), (0.048, h + 0.05), (0.052, h + 0.085), (0.038, h + 0.118), (0, h + 0.13)], "ColorGlow", "#ff2a1a", 16))
rm.part("Beacon_0", [rp.move(lamp, grow)], body, (0, 0, (h + 0.09) * SIZE))
rm.finish("weapons/shot_mine", {"front": (150, 28, 1.0), "low": (120, 8, 1.0), "top": (180, 70, 1.0)})
