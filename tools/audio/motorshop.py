#!/usr/bin/env python3
"""Builds the motors out of the takes of generate.py.

    tools/audio/motorshop.py hear [SLUG ...]            the listener scores all takes of these motors, blind
    tools/audio/motorshop.py look OUT.png SLUG          its best takes from 0 to 700 Hz, with the note that was found
    tools/audio/motorshop.py plan [SLUG ...]            picks stretches and loops, and writes them into catalog/picks.json

A motor needs recordings whose note is known at every moment (`motors.py`). `pulls.py` finds the note by itself; a stretch
is used only where the comb of the motor is plain to see, where the note stays inside the range of this motor, and where
the take is loud enough. `ties.json` beside the picks holds notes that were read off the picture by eye, for takes in
which the search took an overtone.
"""

import json
import sys
import time
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from copy import copy

import numpy as np

import cut
import dsp
import listen
import pulls
import sheet
import vorbis
from catalog import PICKS, SOUNDS
from catalog.engines import _NOTES
from catalog.wishes import MOTORS
from manifest import ASSETS, read_manifest
from takes import Shelf, made

RATE = dsp.RATE
TIES = PICKS.with_name("ties.json")
# The lowest and highest note of each motor, Hz.
RANGES = {
    "dustmite": (36, 240), "zipline": (34, 420), "brickhouse": (34, 320), "nightshift": (38, 340),
    "big_gulch": (34, 300), "ridgeback": (24, 210), "longhaul": (22, 180), "slabside": (25, 210), "thimble": (40, 420),
    "bulwark": (26, 210), "forkful": (38, 210), "skiff": (38, 320),
}  # fmt: skip
# Takes that are heard at once, and seconds of each.
AT_ONCE, SECONDS = 9, 5.5
# From this score on a take is good enough for a motor.
GOOD = 6
# Shortest stretch, seconds, and how far its line may lie below the loudest one, on average and at its worst: 0.1 is 3 dB.
SHORTEST, PLAIN, WORST = 1.0, -0.22, -0.42


def takes_of(slug):
    return {ident: take for ident, take in made().items() if take["sound"] == f"engine/{slug}/tape"}


def loudest(x, seconds):
    """The stretch of this length in which most happens."""
    size = int(seconds * RATE)
    if len(x) <= size:
        return x
    total = np.concatenate([[0.0], np.cumsum(np.sqrt(dsp.moving_mean(x**2, 4800)))])
    start = int(np.argmax(total[size:] - total[:-size]))
    return dsp.fade_out(dsp.fade_in(x[start : start + size], 0.03), 0.05)


def hear(slug):
    """Scores of all takes, in clips of a few, each with the motor that is in the game now."""
    shelf, idents = Shelf(), list(takes_of(slug))
    known = listen.heard().get(f"engine/{slug}/tape", {}).get("motor", {"scores": {}, "heard": {}})
    idents = [i for i in idents if i not in known["scores"]]
    # Every clip gets some takes of every prompt.
    clips = [idents[k :: -(-len(idents) // AT_ONCE)] for k in range(-(-len(idents) // AT_ONCE))] if idents else []
    now = read_manifest().get(f"engine/{slug}/tape", {}).get("takes")
    for number, clip in enumerate(clips):
        waves = {ident: loudest(dsp.to_mono(shelf.wave(ident)), SECONDS) for ident in clip}
        if now:
            waves[listen.NOW] = loudest(vorbis.read(ASSETS / now[len(now) // 2]["file"])[0], SECONDS)
        purpose = (
            f"{MOTORS[slug][0]}. The game cuts these recordings into pieces and follows the throttle of the driver with them, "
            "so it does not matter how the revs move, or whether they do. What matters is the motor itself: real, close, "
            "full, exciting, without music, voices, birds, wind, other cars or a big echo"
        )
        for attempt in range(4):
            try:
                answer = listen.ask(purpose, waves, seed=number)
                break
            except RuntimeError as error:
                print(slug, str(error)[-160:], flush=True)
                time.sleep(5 * attempt * attempt)
        else:
            continue
        known["scores"].update(answer["scores"])
        known["heard"].update(answer["heard"])
        listen.remember(f"engine/{slug}/tape", "motor", known)
    line = sorted(known["scores"].items(), key=lambda s: -s[1])
    print(slug, "now", known["scores"].get(listen.NOW), [s for _, s in line], flush=True)


def note_of(slug, ident, x=None):
    """(times, hz, level) of a take."""
    x = dsp.to_mono(Shelf().wave(ident)) if x is None else x
    ties = json.loads(TIES.read_text()).get(ident) if TIES.exists() else None
    if ties:
        times, hz, _ = pulls.follow(x, lowest=12.0, near=ties)
        return times, hz, np.zeros(len(hz))
    return pulls.line(x, *RANGES[slug])


def best_of(slug, least=GOOD, most=10):
    scores = listen.heard().get(f"engine/{slug}/tape", {}).get("motor", {}).get("scores", {})
    line = sorted(((s, i) for i, s in scores.items() if i != listen.NOW), reverse=True)
    good = [i for s, i in line if s >= least]
    return (good if len(good) >= 4 else [i for _, i in line[:4]])[:most], scores


def stretches(slug, ident):
    """[(from, to, plainness)], and what `note_of` found: where the note of a take can be trusted. A recording may hold
    a change of gear, or run on into another motor: the note has to climb and fall with everything else in the sound."""
    x = dsp.to_mono(Shelf().wave(ident))
    times, hz, level = note_of(slug, ident, x)
    env = dsp.envelope(x, 0.08)[np.minimum((times * RATE).astype(int), len(x) - 1)]
    smooth = lambda line, width: np.convolve(np.pad(line, width // 2, mode="edge"), np.ones(width) / width, mode="valid")
    pace, sure = pulls.slopes(pulls._whitened(x))
    apart = smooth(np.abs(np.gradient(np.log2(hz)) * pulls.STEPS - pace) * sure, 7)
    fine = (smooth(level, 21) > WORST) & (env > np.percentile(env, 95) - 17) & (apart < 1.0)
    edges = np.flatnonzero(np.diff(np.concatenate([[0], fine.astype(int), [0]])))
    found = []
    for a, b in edges.reshape(-1, 2):
        if times[b - 1] - times[a] >= SHORTEST and level[a:b].mean() >= PLAIN:
            found.append((round(float(times[a]), 2), round(float(times[b - 1]), 2), round(1 + float(level[a:b].mean()), 2)))
    return found, times, hz, level


def look(out, slug):
    """Two cells for every take: its spectrum, and the same with the note and twice the note drawn in."""
    idents, scores = best_of(slug)
    cells = []
    for ident in idents:
        found, times, hz, strength = stretches(slug, ident)
        x = dsp.to_mono(Shelf().wave(ident))
        facts = [f"{ident[-6:]} score {scores[ident]}", " ".join(f"{a:.1f}-{b:.1f}:{p}" for a, b, p in found) or "none"]
        plain = sheet.draw_notes(x, facts)
        marked = plain.copy()
        for column in range(sheet.CELL_W):
            second = column / sheet.CELL_W * len(x) / RATE
            i = min(int(np.searchsorted(times, second)), len(hz) - 1)
            inside = any(a <= second <= b for a, b, _ in found)
            row = plain.shape[0] - 1 - int(hz[i] / 700 * 199)
            if sheet.TEXT_H <= row < plain.shape[0]:
                marked[row, column] = (90, 255, 120) if inside else (255, 60, 60)
        cells += [plain, marked]
    sheet.sheet(out, cells, columns=4)
    print(out, len(idents), "takes")


# ---- planning ----

# Stretches of a motor in the game: enough that a cruising car does not sing the same bar over and over.
MOST = 9
# A motor needs its notes on the way up and on the way down, this many different stretches each.
DEEP = 3
# Steps of the note that are counted, per octave.
FINE = 6


def points(times, hz, start, stop, step=0.2):
    """The note as ties for `pulls.follow`: [[second, Hz], ...]."""
    at = np.append(np.arange(start, stop, step), stop)
    return [[round(float(t), 2), round(float(np.interp(t, times, hz)), 1)] for t in at]


def pool_of(slug):
    """All stretches that could be used: dicts, best first."""
    idents, scores = best_of(slug, most=14)
    result = []
    for ident in idents:
        found, times, hz, strength = stretches(slug, ident)
        for start, stop, plain in found:
            inside = (times >= start) & (times <= stop)
            note = hz[inside]
            lowest, highest = RANGES[slug]
            if note.min() < lowest * 0.85 or note.max() > highest * 1.15:
                continue
            result.append({
                "take": ident, "from": start, "to": stop, "near": points(times, hz, start, stop), "plain": plain,
                "score": scores[ident], "low": float(note.min()), "high": float(note.max()),
                "climbs": float(np.log2(note[-1] / note[0])), "times": times[inside], "note": note,
            })  # fmt: skip
    return sorted(result, key=lambda r: -(r["score"] + 3 * r["plain"] + 0.4 * min(r["to"] - r["from"], 4)))


def plan(slug):
    """Chooses stretches until every note of the motor is there several times, going up as well as down."""
    pool = pool_of(slug)
    if not pool:
        return slug, None, "no stretch"
    cell = lambda hz: int(round(np.log2(hz) * FINE))
    low, high = min(r["low"] for r in pool), max(r["high"] for r in pool)
    cells = range(cell(low), cell(high) + 1)
    covered = {way: dict.fromkeys(cells, 0.0) for way in ("up", "down")}
    chosen, tape = [], []

    def worth(stretch, way):
        """How much this stretch adds where the motor is still thin."""
        fresh, slope = 0.0, np.gradient(np.log2(stretch["note"]), stretch["times"])
        if way == "back":
            slope = -slope
        gains = {}
        for note, pace in zip(stretch["note"], slope):
            for direction in ("up", "down"):
                # A held note serves both.
                if (pace > -0.12) if direction == "up" else (pace < 0.12):
                    gains[direction, cell(note)] = gains.get((direction, cell(note)), 0.0) + 0.01
        for (direction, at), seconds in gains.items():
            fresh += min(seconds, 0.5) * max(0.0, 1 - covered[direction].get(at, 0.0) / DEEP)
        return fresh * (stretch["score"] / 8) ** 3 * stretch["plain"] ** 2 * (0.6 if way == "back" else 1.0), gains

    while len(tape) < MOST:
        options = [
            (*worth(r, way), i, way) for i, r in enumerate(pool) for way in ("on", "back") if (i, way) not in chosen
        ]
        if not options:
            break
        value, gains, i, way = max(options, key=lambda o: o[0])
        if value < 0.12 and len(tape) >= 4:
            break
        chosen.append((i, way))
        for (direction, at), seconds in gains.items():
            covered[direction][at] = covered[direction].get(at, 0.0) + min(2 * seconds, 1.0)
        r = pool[i]
        tape.append([r["take"], r["from"], r["to"], r["near"], *(["back"] if way == "back" else [])])
    seen = np.concatenate([pool[i]["note"] for i, _ in chosen])
    text = (
        f"{len(tape)} stretches of {len({t[0] for t in tape})} takes, {sum(t[2] - t[1] for t in tape):.0f} s, "
        f"{seen.min():.0f} to {seen.max():.0f} Hz, scores {sorted({pool[i]['score'] for i, _ in chosen}, reverse=True)}"
    )
    span = [round(float(np.percentile(seen, 2)), 1), round(float(np.percentile(seen, 98)), 1)]
    return slug, {"tape": tape, "span": span, "loops": loops(slug, span, pool)}, text


def loops(slug, span, pool):
    """The four held notes of a motor, each from a stretch that stays long around it and closes without a jump."""
    low, high = span
    notes = [low * (high / low) ** share for share in (0.06, 0.36, 0.66, 0.94)]
    result, shelf = {}, Shelf()
    for speed, note in zip(("idle", "low", "mid", "high"), notes):
        name, options = f"engine/{slug}/{speed}", []
        for wide in (0.3, 0.5, 0.7):
            for r in pool:
                close = np.abs(np.log2(r["note"] / note)) < wide
                edges = np.flatnonzero(np.diff(np.concatenate([[0], close.astype(int), [0]])))
                for a, b in edges.reshape(-1, 2):
                    start, stop = float(r["times"][a]), float(r["times"][b - 1])
                    if stop - start > 0.9:
                        value = min(stop - start, 3.0) + 0.35 * r["score"] + r["plain"] - 2 * wide
                        options.append((value, r, round(start, 2), round(stop, 2)))
        best, sound = None, copy(next(s for s in SOUNDS if s.name == name))
        for value, r, start, stop in sorted(options, key=lambda o: -o[0])[:8]:
            near = [p for p in r["near"] if start - 0.3 <= p[0] <= stop + 0.3]
            sound.cut = {"note": round(note, 1), "held": [start, stop, near]}
            faults = cut.cut(sound, shelf.wave(r["take"]), take=r["take"]).faults
            if best is None or value - 2 * faults > best[0]:
                best = (value - 2 * faults, {"takes": [r["take"]], "cut": sound.cut})
            if faults == 0:
                break
        if best is None:
            return None
        result[name] = best[1]
    return result


# The clockwork motor has no note, only ticks: clockwork.py lays them out at 7, 14, 28 and 55 a second over a whir. The
# pair was picked by ear out of nine. Three octaves up its ticking is a note.
TICKS, WHIR = "sa3-engine.thimble.tape-6fde-3", "sa3-engine.thimble.tape-839e-4"
CLOCKWORK = (("idle", -14), ("low", -10), ("mid", -6), ("high", -3))


def clockwork_picks():
    picks = {
        f"engine/thimble/{speed}": {"takes": [TICKS], "cut": {"note": note, "whir": [WHIR, level]}}
        for (speed, level), note in zip(CLOCKWORK, _NOTES["thimble"])
    }
    return picks | {"engine/thimble/tape": {"cut": {"tape": [[f"engine/thimble/{speed}", 8] for speed, _ in CLOCKWORK]}}}


def write_plans(slugs):
    picks = clockwork_picks() if "thimble" in slugs else {}
    with ProcessPoolExecutor(6) as pool:
        for slug, found, text in pool.map(plan, [slug for slug in slugs if slug != "thimble"]):
            print(f"{slug}: {text}")
            if not found:
                continue
            if found["loops"] is None:
                print(f"{slug}: no held note for a loop")
                continue
            picks[f"engine/{slug}/tape"] = {"cut": {"tape": found["tape"]}}
            picks.update(found["loops"])
            print(f"    span: ({found['span'][0]}, {found['span'][1]})")
    listen.save_picks(picks)


def main():
    what, *rest = sys.argv[1:]
    if what == "hear":
        with ThreadPoolExecutor(8) as pool:
            list(pool.map(hear, rest or MOTORS))
    elif what == "look":
        look(*rest)
    elif what == "plan":
        write_plans(rest or list(MOTORS))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
