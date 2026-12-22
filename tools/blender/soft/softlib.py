# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Helpers for the soft things (cloth, shoes, plush) on top of `toylib`, all under one name.

Every script in this folder starts the same way:

    import os, sys
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import softlib as sl

`softshape`: geometry, `softsolid`: collision shapes, `softparts`: things sewn on, `softstudio`: previews.
"""

from softparts import *  # noqa: F401, F403
from softshape import *  # noqa: F401, F403
from softsolid import *  # noqa: F401, F403
from softstudio import *  # noqa: F401, F403
