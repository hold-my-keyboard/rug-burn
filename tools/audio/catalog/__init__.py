"""Every sound of the game: its name, what it was asked for, and how it is cut.

One file per part of the game. The names are the contract with `game_client/src/audio`; add names freely, but
do not rename one without telling its reader.
"""

from . import engines, game, ground, impacts, interface, music, places, voice, weapons

SOUNDS = [
    sound
    for part in (engines, ground, impacts, weapons, game, interface, places, voice, music)
    for sound in part.SOUNDS
]
