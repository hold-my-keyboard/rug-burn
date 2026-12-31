"""Every sound of the game: its name, what it was asked for, and how it is cut.

One file per part of the game. The names are the contract with `client_audio/src`; add names freely, but
do not rename one without telling its reader.

The take ids in those files, and the options that speak of single takes, belong to the set of the film, whose takes are
not in this repository; `SOUND_SET=film` builds with them. The set of the game asks with the prompts of `wishes.py` too,
and uses the takes in `picks.json`, which `listen.py` writes.
"""

import json
import os
from pathlib import Path

from .model import ENGINE, TAPE
from . import engines, game, ground, impacts, interface, music, places, voice, weapons
from .wishes import MOTORS, TONE, WISHES

PICKS = Path(__file__).with_name("picks.json")
# Options that were made for one certain take.
_OF_TAKES = (
    "only", "plain", "borrow", "with", "also", "whir", "stretches", "without", "until", "own", "track", "speed", "body",
    "lope", "spin", "clean", "take",
)  # fmt: skip

SOUNDS = [
    sound
    for part in (engines, ground, impacts, weapons, game, interface, places, voice, music)
    for sound in part.SOUNDS
]


def _of_the_game():
    picks = json.loads(PICKS.read_text()) if PICKS.exists() else {}
    for sound in SOUNDS:
        if sound.kind == TAPE:
            # Its options are written by motorshop.py.
            sound.prompts = list(MOTORS[sound.name.split("/")[1]][1:])
            sound.cut = {"take": 8.0, **picks.get(sound.name, {}).get("cut", {})}
            sound.want = len(sound.cut.get("tape", ())) or 3
        if sound.kind == ENGINE:
            pick = picks.get(sound.name, {})
            sound.prompts = list(MOTORS[sound.name.split("/")[1]][1:])
            sound.cut, sound.takes = {**pick.get("cut", {}), "only": True}, pick.get("takes", [])
        if sound.name not in WISHES:
            continue
        sound.prompts += [prompt for prompt in WISHES[sound.name][1:] if prompt not in sound.prompts]
        sound.cut = {name: value for name, value in sound.cut.items() if name not in _OF_TAKES}
        if sound.name in TONE:
            sound.cut["tilt"] = TONE[sound.name]
        pick = picks.get(sound.name, {})
        sound.takes, sound.reject = pick.get("takes", []), []
        sound.cut.update(pick.get("cut", {}))
        if sound.takes:
            sound.cut["only"] = True


if os.environ.get("SOUND_SET") != "film":
    _of_the_game()
