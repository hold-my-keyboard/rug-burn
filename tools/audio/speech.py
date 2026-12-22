"""The announcer: finds the spoken lines in long passages, and puts a toy megaphone in front of them.

A passage is one generation in which many lines are spoken with pauses between them. Its transcription, with the
time of every word, lies next to it as `captures/sounds_raw/<generation id>.words.json`: a list of [word, start, end].
"""

import json
import re

import numpy as np

import cut
import dsp
from fetch import RAW
from takes import Shelf

RATE = dsp.RATE


def plain(text):
    """Words only, lower case, for comparing what was asked for with what was heard."""
    text = re.sub(r"\[[^\]]*\]", " ", text.lower()).replace("'", "").replace("’", "")
    return re.sub(r"[^a-z0-9]+", " ", text).split()


def passages():
    """(generation id, words) of every transcribed passage."""
    for file in sorted(RAW.glob("*.words.json")):
        yield file.name.split(".")[0], json.loads(file.read_text())


def spans(line):
    """Where a line is spoken, word for word: [(generation id, start s, end s, gap before, gap after)]."""
    wanted, found = plain(line), []
    for ident, words in passages():
        heard = [(w, start, end) for text, start, end in words for w in plain(text)]
        for i in range(len(heard) - len(wanted) + 1):
            part = heard[i : i + len(wanted)]
            if [w for w, _, _ in part] != wanted:
                continue
            start, end = part[0][1], part[-1][2]
            before = start - heard[i - 1][2] if i else 9.0
            after = heard[i + len(wanted)][1] - end if i + len(wanted) < len(heard) else 9.0
            if min(before, after) > 0.12:
                found.append((ident, start, end, before, after))
    return found


def pieces(sound):
    """One cut per wording: [(label, Cut, line, line)]."""
    shelf, result = Shelf(), []
    for line in sound.prompts:
        best = None
        for ident, start, end, before, after in spans(line):
            label = f"{ident}@{start:.2f}"
            if label in sound.reject:
                continue
            piece = _spoken(shelf.wave(ident), start, end, before, after)
            if label in sound.takes:
                piece.faults = -1
            if best is None or piece.faults < best[1].faults:
                best = (label, piece, line, line)
        if best:
            cut.level(sound, best[1])
            result.append(best)
    return result


def _spoken(raw, start, end, before, after):
    x = dsp.to_mono(raw)
    # The transcription is only good to a tenth of a second: look for the quiet around the words.
    a = max(0, int((start - min(0.25, before * 0.6)) * RATE))
    b = min(len(x), int((end + min(0.45, after * 0.6)) * RATE))
    part = x[a:b]
    env = dsp.envelope(part, 0.01)
    top = np.percentile(env, 98)
    heard = np.flatnonzero(env > top - 38)
    result = cut.Cut(part)
    if not len(heard):
        result.blame(99, "silent")
        return result
    # What comes back after a pause belongs to the next line, what goes before one to the line before.
    lead, tail, pause = int(0.012 * RATE), int(0.09 * RATE), 0.16 * RATE
    first, last = int((start - a / RATE) * RATE), int((end - a / RATE) * RATE)
    gaps = np.flatnonzero(np.diff(heard) > pause)
    begin = max([int(heard[g + 1]) for g in gaps if heard[g + 1] < first + 0.1 * RATE], default=int(heard[0]))
    close = min([int(heard[g]) for g in gaps if heard[g] > last - 0.1 * RATE], default=int(heard[-1]))
    part = part[max(0, begin - lead) : min(len(part), close + tail)]
    if close > len(env) - 200:
        result.blame(2, "end is close to the next line")
    result.wave = megaphone(part)
    seconds = len(part) / RATE
    result.notes.append(f"{seconds:.1f}s")
    return result


def megaphone(x):
    """A small plastic megaphone: the voice a little smaller, squeezed through a horn, driven too hard."""
    x = dsp.fade_in(dsp.fade_out(x, 0.05), 0.004)
    level = np.sqrt(np.mean(x**2)) + 1e-9
    x = x / level * 0.16
    narrow = dsp.filtered(x, dsp.highpass(420) + dsp.highpass(420) + dsp.peaking(1150, 5, 1.6) + dsp.peaking(2600, 6, 1.8), False)
    # The amplifier runs out of battery at the peaks, a little more on one side than on the other.
    driven = np.tanh(2.6 * narrow + 0.12) - np.tanh(0.12)
    horn = dsp.filtered(driven, dsp.lowpass(4600) + dsp.lowpass(5200) + dsp.highpass(300) + dsp.peaking(1700, 3, 2.5), False)
    # The horn answers a few milliseconds later.
    echo = np.zeros_like(horn)
    for delay, gain in ((0.0031, 0.28), (0.0068, -0.16), (0.0112, 0.09)):
        d = int(delay * RATE)
        echo[d:] += gain * horn[:-d]
    clean = dsp.filtered(x, dsp.highpass(180) + dsp.lowpass(9000), False)
    y = horn + echo
    y = y / (np.sqrt(np.mean(y**2)) + 1e-9) + 0.22 * clean / (np.sqrt(np.mean(clean**2)) + 1e-9)
    return dsp.fade_out(y * 0.1, 0.03)
