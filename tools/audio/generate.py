#!/usr/bin/env python3
"""Raw takes of the effects from the sound models that Faber Studio runs on this computer.

    tools/audio/generate.py [--takes N] [--model ID] [--jobs N] [NAME_PART ...]
    tools/audio/generate.py --thin [--takes N] ...      only the best prompts of sounds with too few good takes

Every prompt of a sound (`catalog/`, and the ones written for these models in `catalog/wishes.py`) gets N takes. They lie in
the Faber workspace of this repository, which Git ignores, with a list of what each was made from: `takes.py` finds them
there. Running it again makes only what is missing, a larger N adds to what is there. A name that ends with `!` has to fit
as a whole.

Every job is a Faber of its own (`--headless`) in a workspace of its own: the resident engine makes one take after the
other and leaves the graphics card idle most of the time. Five jobs make about four takes a second.
"""

import argparse
import fcntl
import json
import shutil
import subprocess
import tempfile
import threading
import zlib
from concurrent.futures import ThreadPoolExecutor
from datetime import date
from pathlib import Path
from queue import Empty, Queue

from catalog.model import ENDLESS, PLACE, STING, TRACK, VOICE
from takes import MADE, WORKSPACE, Shelf, made

STABLE = "hf:stabilityai/stable-audio-3-small-sfx"
NAMES = {
    STABLE: ("sa3", "Stable Audio 3 Small SFX"),
    "hf:openmoss-team/moss-soundeffect-v2.0": ("moss", "MOSS SoundEffect v2.0"),
}
# Kinds that are no effects.
OTHER = {VOICE, TRACK, STING}
# Prompts in one call: the model is loaded once for each.
AT_ONCE = 12
_writing = threading.Lock()


def seconds_of(sound):
    """How long a take has to be: a model that gets too much time fills it with a second bang."""
    if "take" in sound.cut:
        return sound.cut["take"]
    if sound.kind == PLACE:
        return 40.0
    if sound.kind in ENDLESS:
        return 8.5
    longest = sound.cut.get("longest", 1.2)
    return 1.6 if longest <= 0.5 else 2.6 if longest <= 1.2 else 4.0


def item(number, sound, prompt, count, first):
    return {
        "name": f"n{number}", "dreadnought_prompt": prompt, "duration_secs": seconds_of(sound), "variations": count,
        "seed": zlib.crc32(f"{sound.name}|{prompt}".encode()) % 1_000_000 + 1000 * first,
        "condition": False, "cull": False, "auto_rank": False, "sidecar": False,
    }  # fmt: skip


def ask(jobs, model, folder):
    """The takes of some jobs, [(sound, prompt, count, first), ...]: {id: facts}. `folder` is an empty workspace."""
    short, title = NAMES[model]
    request = {
        "mode": "ai", "model": model, "format": "flac", "channels": "stereo", "detail": "full", "cull": False,
        "auto_rank": False, "sidecar": False, "write_manifest": False, "output_dir": "Audio/new",
        "items": [item(number, *job) for number, job in enumerate(jobs)],
    }  # fmt: skip
    command = ["faber", "tool", "call", "sound_batch_sfx", json.dumps(request), "-w", str(folder), "--headless", "--json"]
    done = subprocess.run(command, capture_output=True, text=True)
    try:
        items = json.loads(done.stdout)["details"]["items"]
    except (ValueError, KeyError):
        raise RuntimeError((done.stdout + done.stderr)[-400:]) from None
    found = {}
    for entry in items:
        sound, prompt, _, first = jobs[int(entry["name"][1:])]
        stem = f"{short}-{sound.name.replace('/', '.')}-{zlib.crc32(prompt.encode()) & 0xFFFF:04x}"
        for i, take in enumerate(sorted(entry["takes"], key=lambda t: t["index"])):
            ident = f"{stem}-{first + i}"
            file = MADE.parent / sound.name / f"{ident}.flac"
            file.parent.mkdir(parents=True, exist_ok=True)
            shutil.move(folder / take["relative_path"], file)
            found[ident] = {
                "file": str(file.relative_to(WORKSPACE)), "sound": sound.name, "prompt": prompt, "maker": "Faber Studio",
                "model": title, "date": date.today().isoformat(), "seed": take["seed"],
            }  # fmt: skip
    return found


def keep(found):
    MADE.parent.mkdir(parents=True, exist_ok=True)
    with _writing, open(MADE.with_suffix(".lock"), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        info = made()
        info.update(found)
        fresh = MADE.with_suffix(".new")
        fresh.write_text(json.dumps(info, indent=0, ensure_ascii=False))
        fresh.replace(MADE)


def wanted(names, takes, model):
    """[(sound, prompt, count, first), ...]: what is still missing."""
    have, jobs = {}, []
    for take in made().values():
        key = (take["sound"], take["prompt"], take["model"])
        have[key] = have.get(key, 0) + 1
    for sound in Shelf.find(names):
        if sound.kind in OTHER:
            continue
        for prompt in dict.fromkeys(sound.prompts):
            there = have.get((sound.name, prompt, NAMES[model][1]), 0)
            for first in range(there, takes, 12):
                jobs.append((sound, prompt, min(12, takes - first), first))
    return jobs


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*")
    parser.add_argument("--takes", type=int, default=4)
    parser.add_argument("--model", default=STABLE, choices=NAMES)
    parser.add_argument("--jobs", type=int, default=5)
    parser.add_argument("--thin", action="store_true")
    options = parser.parse_args()
    jobs, queue = wanted(options.names, options.takes, options.model), Queue()
    if options.thin:
        import listen

        lines = listen.thin(Shelf.find(options.names))
        jobs = [job for job in jobs if job[1] in lines.get(job[0].name, ())]
    for start in range(0, len(jobs), AT_ONCE):
        queue.put(jobs[start : start + AT_ONCE])
    print(f"{len(jobs)} prompts, {sum(job[2] for job in jobs)} takes", flush=True)
    failed = []

    def work(_):
        folder = Path(tempfile.mkdtemp(prefix="takes_"))
        try:
            subprocess.run(["faber", "workspace", "init", str(folder)], capture_output=True, check=True)
            while True:
                try:
                    part = queue.get_nowait()
                except Empty:
                    return
                for attempt in range(3):
                    try:
                        keep(ask(part, options.model, folder))
                        break
                    except RuntimeError as error:
                        print(f"attempt {attempt + 1}: {error}", flush=True)
                else:
                    failed.extend(part)
                print(f"{queue.qsize() * AT_ONCE} prompts left", flush=True)
        finally:
            shutil.rmtree(folder, ignore_errors=True)

    with ThreadPoolExecutor(options.jobs) as pool:
        list(pool.map(work, range(options.jobs)))
    if failed:
        raise SystemExit("failed: " + " ".join(sorted({job[0].name for job in failed})))


if __name__ == "__main__":
    main()
