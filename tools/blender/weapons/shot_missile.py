# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The homing missile in flight: the one from the rack, a third bigger so that it can be followed by eye.
World size, forward is +Y, the origin is its middle. `Glow_0` is the burning nozzle."""

import ordnance
import toymodel as rm
import toyparts as rp

SIZE = 1.32

rm.tk.start()
grow = rp.Matrix.Scale(SIZE, 4)
body = rm.part("Body", [rp.move(p, grow) for p in ordnance.missile()])
fire = rp.lathe([(0, -0.62), (0.088, -0.612), (0.07, -0.52), (0, -0.50)], "ColorGlow", "#ffb14a", 16, z=(0, 1, 0))
rm.part("Glow_0", [rp.move(fire, grow)], body)
rm.finish("weapons/shot_missile", {"front": (-35, 18, 1.0), "rear": (150, 14, 1.0)})
