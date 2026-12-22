#!/usr/bin/env python3
"""Prompts that still need takes, as lists for the generator.

    tools/audio/wanted.py [NAME_PART ...]            prompts without any take
    tools/audio/wanted.py --below N [NAME_PART ...]  sounds with fewer than N takes for each file wanted

One list per length and loop setting, at most 20 prompts each: a reply carries no more than 20 links.
"""

import json
import sys

from catalog.model import ENDLESS, TRACK, VOICE
from takes import Shelf

LONGEST_LIST = 20


def seconds_of(sound):
    if sound.kind in ENDLESS:
        return sound.cut.get("take", 8), True
    return sound.cut.get("take", 1.5 if sound.cut.get("longest", 1.0) <= 1.2 else 3), False


def main(args):
    below = 0.0
    if args[:1] == ["--below"]:
        below, args = float(args[1]), args[2:]
    shelf, lists = Shelf(), {}
    for sound in shelf.find(args):
        if sound.kind in (VOICE, TRACK):
            continue
        for prompt in sound.prompts:
            have = len([t for t in shelf.by_prompt.get(prompt, []) if t not in sound.reject])
            if have == 0 or have * len(sound.prompts) < below * sound.want:
                lists.setdefault(seconds_of(sound), []).append((sound.name, prompt))
    for (seconds, loop), wanted in sorted(lists.items()):
        for start in range(0, len(wanted), LONGEST_LIST):
            part = wanted[start : start + LONGEST_LIST]
            print(f"## {seconds}s loop={loop} {len(part)}: " + " ".join(name for name, _ in part))
            print(json.dumps([{"text": prompt} for _, prompt in part], ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
