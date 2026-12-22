# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""A tiny model that uses every step. Copy it to start a new one: tools/game model example --preview"""

import toylib as tk

tk.start()
body = tk.box("Body", (3, 6, 1.2), (0, 0, 1.2), "BodyPaint", bevel=0.25)
arch = tk.cylinder("Arch", 0.8, 4, (0, 1.8, 0.6), axis="X", sides=40)
body = tk.cut(body, arch)
badge = tk.text("Badge", "64", 1.4, 0.12, "Chrome", bevel=0.02)
badge.location = (0, -1, 1.85)
body = tk.join("Body", [body, badge])
tk.finish(body)
bumper = tk.box("Part_FrontBumper", (3.1, 0.4, 0.5), (0, 3.1, 0.8), "Chrome", bevel=0.12)
tk.finish(tk.pivot(bumper, (0, 3.0, 0.8)))
tk.socket("Muzzle", (0, 3.4, 2.0))
tk.export("example")
if tk.wants_preview():
    tk.preview("example", views=("front", "rear"))
