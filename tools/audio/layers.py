"""Sounds out of several takes, for what the generator does not give in one: a third variation out of two, the knock
that a crunch lacks, small things raining down after a blast.

Every part is cut for its own sound first, so all levels are dB against the finished file of that sound.
"""

from functools import lru_cache

import numpy as np

import cut
import dsp
import forge
from catalog import SOUNDS
from catalog.model import HIT
from takes import Shelf

RATE = dsp.RATE
# Two takes played as one event: their speeds, turn by turn. Far enough from each other and from the takes themselves.
PAIRS = ((0.94, 1.08), (1.1, 0.92), (0.87, 1.0), (1.0, 1.17))
# The second one is a little quieter, dB, so that one of them leads.
SECOND = -3.0
# Strongest moments further apart than this many seconds are two events; those takes begin together instead.
APART = 0.12


def taken_apart(label):
    """`id#2~0.88` as (id, number of the event, speed)."""
    ident, _, speed = label.partition("~")
    ident, _, event = ident.partition("#")
    return ident, int(event or 1) - 1, float(speed or 1)


@lru_cache(maxsize=None)
def good_takes(name):
    """The usable takes of a sound, cut and levelled as for its own files: [(label, wave)]."""
    sound, shelf = next(s for s in SOUNDS if s.name == name), Shelf()
    result = []
    for label in sound.takes or shelf.takes_of(sound):
        ident, event, speed = taken_apart(label)
        piece = cut.cut(sound, shelf.wave(ident), event, speed, take=ident)
        if piece.faults < cut.USABLE or sound.cut.get("only"):
            result.append((label, piece.wave))
    if not result:
        raise SystemExit(f"{name} has no usable take to lay over another sound")
    return result


def laid(parts):
    """One wave out of [(wave, seconds later, dB), ...]."""
    begins = [round(later * RATE) for _, later, _ in parts]
    total = np.zeros(max(begin + len(wave) for begin, (wave, _, _) in zip(begins, parts)))
    for begin, (wave, _, level) in zip(begins, parts):
        total[begin : begin + len(wave)] += wave * dsp.gain(level)
    return total


def pairs(sound, shelf, labels):
    """Variations out of two good takes each: [(label, Cut)], made one by one as they are asked for."""
    couples = [(a, b) for i, a in enumerate(labels) for b in labels[i + 1 :] if a.split("#")[0] != b.split("#")[0]]
    for turn in range(len(PAIRS)):
        for i, couple in enumerate(couples):
            speeds = PAIRS[(turn + i) % len(PAIRS)]
            cuts = []
            for label, speed in zip(couple, speeds):
                ident, event, _ = taken_apart(label)
                cuts.append(cut.cut(sound, shelf.wave(ident), event, speed, take=ident))
            first, second = cuts
            if max(first.faults, second.faults) > cut.USABLE + 1 and not sound.cut.get("only"):
                continue
            both = cut.Cut(cut.slim(sound, _as_one(sound, first.wave, second.wave)), max(first.faults, second.faults), ["pair"])
            cut.level(sound, both)
            yield " + ".join(f"{label}~{speed:g}" for label, speed in zip(couple, speeds)), both


def _as_one(sound, first, second):
    """Lays two takes over each other so that their strongest moments fall together: one knock, not two."""
    top = lambda wave: int(np.argmax(dsp.envelope(wave, 0.003)))
    late = top(first) - top(second) if sound.kind == HIT else 0
    if abs(late) > APART * RATE:
        late = 0
    if late < 0:
        second, late = dsp.fade_in(second[-late:], 0.002), 0
    return laid([(first, 0.0, 0.0), (second, late / RATE, SECOND)])


def topped(sound, label, piece, turn):
    """`add` and `rain` of the catalogue over a finished variation. Every `turn` gets other takes of them."""
    parts, labels = [(piece.wave, 0.0, 0.0)], [label]
    for name, later, level, speed in sound.cut.get("add", ()):
        takes = good_takes(name)
        other, wave = takes[turn % len(takes)]
        parts.append((dsp.resampled(wave, speed), later, level))
        labels.append(f"{other}~{speed:g}")
    if "rain" in sound.cut:
        drops, used = _rain(np.random.default_rng([64, turn]), **sound.cut["rain"])
        parts = [(piece.wave, 0.0, sound.cut["rain"]["bed"]), *drops]
        labels += used
    wave = laid(parts)
    options = cut.options_of(sound, taken_apart(label.split(" + ")[0])[0])
    if forge.wanted(options):
        wave = forge.forged(wave, options)
    if "fall" in sound.cut:
        wave = cut.dying(sound, wave)
    result = cut.Cut(cut.slim(sound, wave), piece.faults, piece.notes)
    cut.level(sound, result)
    return " + ".join(labels), result


def _rain(random, seconds, drops, things, bed):
    """Single small hits, thick at first, then ever thinner and quieter. `things`: [(sound, share, dB), ...]. The take
    itself lies `bed` dB under its own level as the dust between them."""
    share = np.array([s for _, s, _ in things], dtype=float)
    parts, used = [], []
    for i in range(drops):
        # The first one falls at once, or the ear cannot tell where it begins.
        time = 0.0 if i == 0 else random.beta(1.0, 2.4)
        name, _, level = things[random.choice(len(things), p=share / share.sum())]
        takes = good_takes(name)
        label, wave = takes[random.integers(len(takes))]
        quieter = 0.0 if i == 0 else 12 * random.random() + 7 * time
        parts.append((dsp.resampled(wave, 2 ** random.uniform(-0.4, 0.35)), time * seconds, level - quieter))
        used.append(label)
    return parts, sorted(set(used))
