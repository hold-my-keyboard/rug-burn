# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""A blob of oil in the air. World size, forward is +Y."""

import globs
import toymodel as rm

rm.tk.start()
rm.part("Body", [globs.glob(*globs.OIL, 11)], angle=80)
rm.finish("weapons/shot_oil", {"front": (-35, 18, 1.0), "rear": (150, 14, 1.0)})
