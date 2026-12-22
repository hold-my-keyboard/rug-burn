#!/usr/bin/env python3
"""The announcer's lines as passages to be spoken in one go, which keeps one voice and one mood per passage.

    tools/audio/passages.py            all lines
    tools/audio/passages.py --missing  only lines that no transcribed passage contains
"""

import json
import sys

import speech
from catalog.voice import LINES

LINES_EACH = 12
MOODS = {
    "[shouting, thrilled]": ("countdown", "go", "first_wreck", "wreck", "crush", "streak", "race_finish_1", "result_victory", "big_jump", "clock"),
    "[excited, cheerful]": ("mode", "lead_gained", "lead_changed", "lead_marmalade", "lead_blueberry", "zone_moved", "zone_gained", "zone_captured", "zone_marmalade", "zone_blueberry", "race_lap", "race_final", "race_fastest", "race_overtake", "race_finish", "result_marmalade", "result_blueberry", "joined", "garage"),
    "[dismayed, comic]": ("own_wreck", "lead_lost", "zone_lost", "zone_moving", "race_wrong", "result_defeat", "result_draw", "low_health", "left"),
}  # fmt: skip


def mood_of(name):
    fits = [(len(part), mood) for mood, parts in MOODS.items() for part in parts if name.startswith(f"voice/{part}")]
    return max(fits)[1]


def main(missing):
    for mood in MOODS:
        lines = [line for name, lines in LINES.items() if mood_of(name) == mood for line in lines]
        if missing:
            lines = [line for line in lines if not speech.spans(line)]
        parts = -(-len(lines) // LINES_EACH)
        for i in range(parts):
            part = lines[i::parts]
            print(json.dumps({"text": f"{mood} " + " [long pause] ".join(part)}, ensure_ascii=False) + ",")


if __name__ == "__main__":
    main("--missing" in sys.argv)
