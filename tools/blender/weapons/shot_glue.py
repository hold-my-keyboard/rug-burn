# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""A blob of glue in the air. World size, forward is +Y."""

import globs
import toymodel as rm

rm.tk.start()
rm.part("Body", [globs.glob("ColorPlastic", "#f7f2e4", 5)], angle=80)
rm.finish("weapons/shot_glue", {"front": (-35, 18, 1.0), "rear": (150, 14, 1.0)})
