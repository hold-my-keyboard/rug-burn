#!/usr/bin/env python3
"""Lets another AI listen, blind, and keeps the takes that it likes.

    tools/audio/listen.py [--jobs N] [--round 1|2|all] [--again] [NAME_PART ...]
    tools/audio/listen.py --thin [NAME_PART ...]        names of sounds with too few good takes, and their best prompts
    tools/audio/listen.py --round 3 [NAME_PART ...]     hears takes that were made after the first round
    tools/audio/listen.py --report [NAME_PART ...]      what was heard, worst sounds first

Claude cannot hear. Gemini can, through `agy`, Google's command line agent. All candidates for a sound go into one clip,
equally loud and shuffled, and the question names them by letters only. The file that is in the game now is always one of
them, so a new take has to win against it without anybody knowing which is which.

The first round hears many takes as they were made. The second one hears the best of them again, each plain and with the
punch that the catalogue gives this sound (`forge.py`), and the scores of both rounds together decide. What wins goes into
`catalog/picks.json`; `build.py` makes the files from it. Every answer is kept in the Faber workspace (`HEARD`).
"""

import argparse
import fcntl
import hashlib
import json
import os
import random
import shutil
import subprocess
import tempfile
import threading
import time
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

import cut
import dsp
import vorbis
from build import candidates
from catalog import PICKS, SOUNDS
from catalog.model import ENDLESS, STEREO
from catalog.wishes import WISHES
from manifest import ASSETS, read_manifest
from takes import WORKSPACE, Shelf, made

HEARD = WORKSPACE / "Audio" / "SFX" / "heard.json"
MODEL = "gemini-4-neon-high"
# The first round sorts out: the quick listener names the same best takes in a third of the time.
QUICK = "gemini-4-neon-low"
RATE = dsp.RATE
# Candidates in the first round, and seconds of each: of a loop one wants to hear its seam as well.
SHORT, LONG = 14, 9
LOOP_SECONDS = 4.5
# From this score on a take may go into the game beside a better one, and how much worse it may be.
GOOD, NEAR = 6.0, 1.75
NOW = "now"
# The set that has to be beaten. `BEFORE=FOLDER` names a copy of it, for when the new one is being built into assets/audio.
BEFORE = Path(os.environ.get("BEFORE", ASSETS))
FORM = {
    "type": "object",
    "required": ["scores", "best", "advice"],
    "properties": {
        "scores": {
            "type": "array",
            "items": {
                "type": "object",
                "required": ["letter", "score", "heard", "wrong"],
                "properties": {
                    "letter": {"type": "string"}, "score": {"type": "integer"}, "heard": {"type": "string"},
                    "wrong": {"type": "string"},
                },
            },
        },
        "best": {"type": "string"},
        "advice": {"type": "string"},
    },
}  # fmt: skip
QUESTION = """Listen to the audio file {clip} with your file viewing tool. Use only your ears: run no commands, write no \
scripts, open no other file.

You are the audio director of a loud, fast arcade game: twelve die-cast toy cars with real weapons fight and race through \
a child's bedroom. Attitude: hyper-energetic 1990s arcade, playfully aggressive, big, punchy, crunchy, thick, tactile, \
exciting; never polite, thin, muddy, cutesy or like a stock library. The clip holds {count} candidates for one sound, one \
after the other, all at the same loudness: {when}. It ends at {end:.1f} s.

What it is for: {purpose}.{loop}

It is heard again and again inside a loud mix. Be brutally honest and use the whole scale from 1 to 10: 5 is passable, 8 \
would ship in a big production, 10 is unforgettable. A sound that is not what it is for gets at most 3. Score every \
candidate by its letter, say in a few words what you hear and what is wrong (empty if nothing), name the best letter, and \
give one sentence of advice how to make the best one better by processing or layering."""
ENDLESS_NOTE = (
    " In the game it is an endless loop, every candidate is a few seconds of it, played over the place where the end meets"
    " the beginning: ticks that come round, swells and pulses that do not belong there wear out fast"
)
_writing = threading.Lock()


def heard():
    return json.loads(HEARD.read_text()) if HEARD.exists() else {}


def remember(name, round_, answer):
    with _writing, open(HEARD.with_suffix(".lock"), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        info = heard()
        info.setdefault(name, {})[round_] = answer
        fresh = HEARD.with_suffix(".new")
        fresh.write_text(json.dumps(info, indent=0, ensure_ascii=False))
        fresh.replace(HEARD)


def ask(purpose, waves, endless=False, model=MODEL, seed=0):
    """`waves` = {label: wave}. Returns {"scores": {label: score}, "heard": {label: words}, "advice": ...}."""
    labels = list(waves)
    random.Random(seed).shuffle(labels)
    letters = {chr(65 + i): label for i, label in enumerate(labels)}
    parts, when, at = [], [], 0.0
    for letter, label in letters.items():
        wave = waves[label] if waves[label].ndim == 1 else waves[label].mean(axis=0)
        wave = wave * dsp.gain(-18 - dsp.loudness_burst(wave))
        wave = wave * min(1.0, 0.95 / max(np.abs(wave).max(), 1e-9))
        when.append(f"{letter} at {at:.1f} s")
        parts += [wave, np.zeros(int(0.5 * RATE))]
        at += len(wave) / RATE + 0.5
    folder = Path(tempfile.mkdtemp(prefix="listen_"))
    try:
        clip = folder / "clip.wav"
        command = ["ffmpeg", "-v", "error", "-f", "f32le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-c:a", "pcm_s16le", str(clip)]
        subprocess.run(command, input=np.concatenate(parts).astype(np.float32).tobytes(), check=True)
        question = QUESTION.format(
            clip=clip, count=len(letters), when=", ".join(when), end=at, purpose=purpose, loop=ENDLESS_NOTE + "." if endless else ""
        )
        command = [
            "agy", "--print", question, "--output-format", "json", "--model", model, "--mode", "auto",
            "--dangerously-skip-permissions", "--disable-slash-commands", "--print-timeout", "300s", "--add-dir", str(folder),
            "--json-schema", json.dumps(FORM),
        ]  # fmt: skip
        done = subprocess.run(command, capture_output=True, text=True, cwd=folder, timeout=330)
    finally:
        shutil.rmtree(folder, ignore_errors=True)
    try:
        answer = json.loads(done.stdout.strip().splitlines()[-1])["structured_output"]
        scores = {letters[s["letter"].strip()[:1]]: int(s["score"]) for s in answer["scores"]}
    except (ValueError, KeyError, IndexError, TypeError):
        raise RuntimeError((done.stdout + done.stderr)[-300:]) from None
    if set(scores) != set(labels):
        raise RuntimeError(f"scores for {len(scores)} of {len(labels)}")
    words = {letters[s["letter"].strip()[:1]]: f"{s['heard']} | {s['wrong']}" for s in answer["scores"]}
    return {"scores": scores, "heard": words, "advice": answer["advice"], "model": model}


# ---- candidates ----


def in_the_game(sound, manifest):
    takes = manifest.get(sound.name, {}).get("takes", [])
    return vorbis.read(BEFORE / takes[0]["file"]).mean(axis=0) if takes else None


def excerpt(sound, wave):
    """A loop from its middle over the seam, anything else whole."""
    wave = wave if wave.ndim == 1 else wave.mean(axis=0)
    if sound.kind not in ENDLESS:
        return wave
    size = int(LOOP_SECONDS * RATE)
    start = max(0, len(wave) - size // 2)
    piece = np.take(wave, np.arange(start, start + size), mode="wrap")
    return dsp.fade_out(dsp.fade_in(piece, 0.03), 0.05)


def dressed(sound, label, punched):
    """The cut of a take, plain or with the punch of its sound."""
    ident, _, event = label.partition("#")
    options = dict(sound.cut)
    sound.cut = {**options, "plain": [] if punched else [ident]}
    try:
        return cut.cut(sound, Shelf().wave(ident), int(event or 1) - 1, take=ident)
    finally:
        sound.cut = options


def first_choice(sound, count):
    """The takes with the fewest faults, in turn from every prompt, so that the listener hears all ideas."""
    shelf = Shelf()
    chosen, sound.takes = sound.takes, []
    options, sound.cut = sound.cut, {k: v for k, v in sound.cut.items() if k not in ("punch", "only")}
    try:
        found = candidates(sound, shelf)
    finally:
        sound.takes, sound.cut = chosen, options
    lines = defaultdict(list)
    for label, piece in sorted(found, key=lambda f: f[1].faults + 3 * ("#" in f[0])):
        if piece.faults < 2 * cut.USABLE:
            lines[shelf.info[label.split("#")[0]]["prompt"]].append((label, piece))
    result = []
    while any(lines.values()) and len(result) < count:
        for line in lines.values():
            if line and len(result) < count:
                result.append(line.pop(0))
    return result


def first_round(sound, manifest):
    endless = sound.kind in ENDLESS
    waves = {label: excerpt(sound, piece.wave) for label, piece in first_choice(sound, LONG if endless else SHORT)}
    if not waves:
        raise RuntimeError("no usable take")
    now = in_the_game(sound, manifest)
    if now is not None:
        waves[NOW] = excerpt(sound, now)
    return ask(WISHES[sound.name][0], waves, endless, QUICK, seed=1)


def second_round(sound, manifest, first):
    """`label` is a plain take, `label!` the same one with punch."""
    ranking = sorted((s, label) for label, s in first["scores"].items() if label != NOW)[::-1]
    endless = sound.kind in ENDLESS
    best = [label for _, label in ranking[: 4 if endless else max(4, min(sound.want + 1, 7))]]
    waves = {}
    for label in best:
        waves[label] = excerpt(sound, dressed(sound, label, False).wave)
        if "punch" in sound.cut:
            waves[f"{label}!"] = excerpt(sound, dressed(sound, label, True).wave)
    now = in_the_game(sound, manifest)
    if now is not None:
        waves[NOW] = excerpt(sound, now)
    return ask(WISHES[sound.name][0], waves, endless, seed=2)


def third_round(sound, manifest, rounds):
    """Takes that nobody has heard yet, among them the best one so far, plain or with punch as it won."""
    endless, options = sound.kind in ENDLESS, sound.cut
    known = {label.rstrip("!").split("#")[0] for number in rounds for label in rounds[number]["scores"]}
    scores = totals(rounds)
    best = max((label for label in scores if label != NOW), key=scores.get)
    fresh = [(label, piece) for label, piece in first_choice(sound, 60) if label.split("#")[0] not in known]
    waves = {best: excerpt(sound, dressed(sound, best.rstrip("!"), best.endswith("!")).wave)}
    punched = "punch" in options and best.endswith("!")
    for label, _ in fresh[: 7 if endless else 12]:
        waves[f"{label}!" if punched else label] = excerpt(sound, dressed(sound, label, punched).wave)
    if len(waves) < 2:
        raise RuntimeError("no new take")
    return ask(WISHES[sound.name][0], waves, endless, seed=3)


# ---- choice ----


def totals(rounds):
    """Average of all rounds a take was in. With punch it shares the first round, which heard it plain."""
    first, second = rounds.get("1", {}).get("scores", {}), rounds.get("2", {}).get("scores", {})
    if not second:
        return {label: float(score) for label, score in first.items()}
    # The second hearing had fewer candidates and the finished sound: it counts twice.
    result = {label: (2 * score + first.get(label.rstrip("!"), score)) / 3 for label, score in second.items()}
    third = rounds.get("3", {}).get("scores", {})
    for label, score in third.items():
        result[label] = (result[label] + score) / 2 if label in result else float(score)
    return result


def choice(sound, rounds):
    """What goes into picks.json, and the score of the best take."""
    scores = totals(rounds)
    line = sorted(((s, label) for label, s in scores.items() if label != NOW), reverse=True)
    if not line:
        return None, 0.0
    top, takes, plain = line[0][0], [], []
    for score, label in line:
        ident = label.rstrip("!")
        if ident in takes or len(takes) >= sound.want or (takes and (score < top - NEAR or score < GOOD)):
            continue
        takes.append(ident)
        if not label.endswith("!") and "punch" in sound.cut:
            plain.append(ident.split("#")[0])
    pick = {"takes": takes, "score": round(top, 1), "before": round(scores.get(NOW, 0.0), 1)}
    if plain:
        pick["cut"] = {"plain": plain}
    return pick, top


def save_picks(changed):
    """Lays some picks over those in the file; another program may be writing there too."""
    with open(HEARD.with_suffix(".lock"), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        picks = json.loads(PICKS.read_text()) if PICKS.exists() else {}
        picks.update(changed)
        lines = [f" {json.dumps(name)}: {json.dumps(pick, ensure_ascii=False)}" for name, pick in sorted(picks.items())]
        PICKS.write_text("{\n" + ",\n".join(lines) + "\n}\n")


def write_picks(names):
    picks, rounds = {}, heard()
    for sound in SOUNDS:
        if sound.name in names and sound.name in rounds:
            pick, _ = choice(sound, rounds[sound.name])
            if pick:
                picks[sound.name] = pick
    save_picks(picks)


def thin(sounds):
    """{name: [its best prompts]} for sounds with less than two thirds of the good takes they need, or no very good one."""
    info, rounds, result = made(), heard(), {}
    for sound in sounds:
        if "2" not in rounds.get(sound.name, {}):
            continue
        pick, top = choice(sound, rounds[sound.name])
        if len(pick["takes"]) >= np.ceil(sound.want * 2 / 3) and top >= 7:
            continue
        lines = defaultdict(list)
        for label, score in rounds[sound.name]["1"]["scores"].items():
            if label != NOW:
                lines[info[label.split("#")[0]]["prompt"]].append(score)
        # The prompt with the best takes counts, not the one with the best average.
        worth = {prompt: np.mean(sorted(scores)[-2:]) for prompt, scores in lines.items()}
        result[sound.name] = sorted(worth, key=worth.get, reverse=True)[:2]
    return result


def report(sounds):
    rounds, lines = heard(), []
    for sound in sounds:
        if sound.name not in rounds:
            continue
        scores = totals(rounds[sound.name])
        pick, top = choice(sound, rounds[sound.name])
        last = rounds[sound.name].get("2") or rounds[sound.name]["1"]
        best = max((label for label in last["scores"] if label != NOW), key=last["scores"].get)
        lines.append((top, sound.name, scores.get(NOW, 0.0), len(pick["takes"]), sound.want, last["heard"][best], last["advice"]))
    for top, name, now, have, want, words, _ in sorted(lines):
        print(f"{top:4.1f} (now {now:4.1f}) {have}/{want} {name}: {words[:170]}")
    if lines:
        new, old = np.array([line[0] for line in lines]), np.array([line[2] for line in lines])
        print(f"{len(lines)} sounds, {new.mean():.1f} on average, now in the game {old.mean():.1f}; {(new > old).sum()} better, "
              f"{(new >= 7).sum()} with 7 or more")  # fmt: skip


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*")
    # Every question starts a program that looks up many addresses. Thirty at once were too much for a home's name server.
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--round", default="all", choices=("1", "2", "3", "all"))
    parser.add_argument("--again", action="store_true", help="ask again although there is an answer")
    parser.add_argument("--report", action="store_true")
    parser.add_argument("--thin", action="store_true")
    options = parser.parse_args()
    sounds = [s for s in Shelf.find(options.names) if s.name in WISHES]
    if options.report:
        return report(sounds)
    if options.thin:
        for name, prompts in thin(sounds).items():
            print(name, *prompts, sep="\n    ")
        return None
    manifest, known = read_manifest(BEFORE / "manifest.ron"), heard()

    def run(sound):
        rounds = {} if options.again and options.round in ("1", "all") else dict(known.get(sound.name, {}))
        for number in ("1", "2") if options.round == "all" else options.round:
            if number in rounds and not options.again:
                continue
            for attempt in range(5):
                try:
                    answer = (
                        first_round(sound, manifest) if number == "1"
                        else second_round(sound, manifest, rounds["1"]) if number == "2"
                        else third_round(sound, manifest, rounds)
                    )  # fmt: skip
                    break
                except (RuntimeError, subprocess.SubprocessError) as error:
                    answer = None
                    time.sleep(5 * attempt * attempt)
                    print(f"{sound.name} round {number}, attempt {attempt + 1}: {str(error)[-200:]}", flush=True)
            if answer is None:
                return
            answer["id"] = hashlib.sha1(json.dumps(answer, sort_keys=True).encode()).hexdigest()[:8]
            rounds[number] = answer
            remember(sound.name, number, answer)
        pick, top = choice(sound, rounds)
        print(f"{sound.name}: {top:.1f}, now {pick['before']}, {len(pick['takes'])} of {sound.want}", flush=True)

    with ThreadPoolExecutor(options.jobs) as pool:
        list(pool.map(run, sounds))
    write_picks({s.name for s in sounds})


if __name__ == "__main__":
    main()
