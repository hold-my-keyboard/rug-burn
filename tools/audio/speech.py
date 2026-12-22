"""The announcer: takes the chosen lines out of the recordings and sends them through the loudspeakers of an arena.

The voice reads several lines in one go, with pauses between them: that gives it more swing than single words have. When
which word is spoken lies next to a recording as `captures/sounds_raw/<generation id>.words.json`: a list of
[word, start, end]. The catalogue names the recording of every line, chosen by ear: `<generation id>@<second>` for a line
inside a passage, `<generation id>` alone for a recording that holds nothing else.
"""

import json
import re

import numpy as np

import cut
import dsp
import forge
from fetch import RAW
from takes import LISTED, Shelf

RATE = dsp.RATE
# Steps and width of the windows in which the voice is looked for.
HOP, WINDOW = 480, 1920
# A gap this long: nothing else is spoken on that side of the line.
ALONE = 9.0
# The hall rings on for this long after the last word. The game lets the next line begin over it.
RING = 0.5
# Echoes from the far side of the arena: (seconds, dB) for the left and for the right ear.
ECHOES = [((0.062, -12), (0.131, -18)), ((0.071, -12), (0.149, -18))]
# Lines that begin or end with a sound the vocal cords have no part in, and how many seconds such a sound may last.
WHISPER_FIRST = re.compile(r"[cfhkpqstx]", re.IGNORECASE)
WHISPER_LAST = re.compile(r"([cdfhkpstx]|[cfkpstz]e)$", re.IGNORECASE)
WHISPER = 0.3
# The same for all other lines: a voice starts at once, but dies away in a rattle.
ATTACK, RATTLE = 0.04, 0.14


def plain(text):
    """Words only, lower case, for comparing what was asked for with what was heard."""
    text = re.sub(r"\[[^\]]*\]", " ", text.lower()).replace("'", "").replace("’", "")
    return re.sub(r"[^a-z0-9]+", " ", text).split()


def spoken(prompt):
    """The line without the hint in brackets how to say it."""
    return re.sub(r"\s*\[[^\]]*\]\s*", " ", prompt).strip()


def passages():
    """(generation id, words) of every recording whose words are known."""
    for file in sorted(RAW.glob("*.words.json")):
        yield file.name.split(".")[0], json.loads(file.read_text())


def spans(line):
    """Where a line is spoken: [(generation id, start s, end s, gap before, gap after)]. Dots part the lines of a passage."""
    wanted, found = plain(line), []
    for ident, words in passages():
        lines = [[]]
        for text, start, end in words:
            if plain(text):
                lines[-1].append((text, start, end))
            elif lines[-1]:
                lines.append([])
        lines = [part for part in lines if part]
        for i, part in enumerate(lines):
            if [word for text, _, _ in part for word in plain(text)] == wanted:
                start, end = part[0][1], part[-1][2]
                before = start - lines[i - 1][-1][2] if i else ALONE
                after = lines[i + 1][0][1] - end if i + 1 < len(lines) else ALONE
                found.append((ident, start, end, before, after))
    return found


def recordings(prompt, shelf):
    """Every recording of a line: {label: (generation id, start s, end s, gap before, gap after)}."""
    found = {f"{ident}@{start:.2f}": (ident, start, *rest) for ident, start, *rest in spans(spoken(prompt))}
    for ident in shelf.by_prompt.get(prompt[:LISTED], []):
        found[ident] = (ident, 0.0, 0.0, ALONE, ALONE)
    return found


def pieces(sound):
    """One cut per line: [(label, Cut, prompt, line)]."""
    shelf, result = Shelf(), []
    # Two wordings may have the same words. They get recordings of their own.
    gone = set(sound.reject)
    for prompt in sound.prompts:
        found = {label: where for label, where in recordings(prompt, shelf).items() if label not in gone}
        label = next((take for take in sound.takes if take in found), next(iter(found), None))
        if label is None:
            continue
        gone.add(label)
        ident, *where = found[label]
        piece = said(spoken(prompt), shelf.wave(ident), *where)
        if piece.faults < 99:
            piece.wave = arena(piece.wave)
            cut.level(sound, piece)
            result.append((label, piece, prompt, spoken(prompt)))
    return result


def said(line, raw, start, end, before, after):
    """The words of the line, spoken from `start` to `end`, with nothing before and nothing after them."""
    x = dsp.to_mono(raw)
    env = dsp.envelope(x, 0.01)
    # The times are only good to a tenth of a second: the line ends where it is quietest between it and its neighbours.
    a = 0 if before >= ALONE else _quietest(env, start - before - 0.1, start + 0.08)
    b = len(x) if after >= ALONE else _quietest(env, end - 0.08, end + after + 0.1)
    part, env = x[a:b], env[a:b]
    result = cut.Cut(part)
    top = np.percentile(env, 98)
    heard = np.flatnonzero(env > top - 38)
    if not len(heard) or top < -60:
        result.blame(99, "silent")
        return result
    if (before < ALONE and env[0] > top - 22) or (after < ALONE and env[-1] > top - 22):
        result.blame(2, "runs into its neighbour")
    begin, close = max(0, heard[0] - int(0.012 * RATE)), min(len(part), heard[-1] + int(0.09 * RATE))
    # Nobody knows when the last word of a take of its own ends: then the rattle may last twice as long.
    known = int(end * RATE) - a - begin if after < ALONE else 0
    result.wave = _without_gasps(dsp.fade_in(dsp.fade_out(part[begin:close], 0.05), 0.004), line, known)
    result.notes.append(f"{len(result.wave) / RATE:.1f}s")
    return result


def _without_gasps(x, line, known):
    """Whoever shouts like this gasps before it and wheezes after it, and the compressor would make that as loud as the
    words. So only a consonant may stand outside the voice. `known`: until where the last word lasts at least, if that is
    known."""
    # One such window can be chance, a row of them is a voice.
    voice = np.flatnonzero(dsp.moving_mean(_voiced(x).astype(float), 5) > 0.7) * HOP
    if not len(voice):
        return x
    letters = re.sub(r"[^A-Za-z]", "", line) or "a"
    first = voice[0] - (WHISPER if WHISPER_FIRST.match(letters) else ATTACK) * RATE
    rattle = WHISPER if WHISPER_LAST.search(letters) else RATTLE if known else 2 * RATTLE
    last = max(voice[-1] + WINDOW + rattle * RATE, known)
    fade, times = 0.07 * RATE, np.arange(len(x))
    x = x * np.clip((times - first) / (fade / 3) + 1, 0, 1) * np.clip((last - times) / fade + 1, 0, 1) ** 2
    return x[max(0, int(first - fade / 3)) : int(last + fade)]


def _voiced(x):
    """For every hundredth of a second whether the vocal cords swing: then the wave repeats itself."""
    x = dsp.filtered(x, dsp.highpass(80) + 2 * dsp.lowpass(1100))[::4]
    hop, window, rate = HOP // 4, WINDOW // 4, RATE // 4
    frames = np.stack([x[i : i + window] for i in range(0, max(1, len(x) - window), hop) if i + window <= len(x)])
    frames = frames - frames.mean(axis=1, keepdims=True)
    again = np.fft.irfft(np.abs(np.fft.rfft(frames, 4 * window)) ** 2)[:, :window]
    again /= (again[:, :1] + 1e-12) * np.maximum(1 - np.arange(window) / window, 0.2)
    level = dsp.db(np.sqrt((frames**2).mean(axis=1)))
    return (again[:, rate // 480 : rate // 75].max(axis=1) > 0.6) & (level > np.percentile(level, 95) - 20)


def _quietest(env, start, end):
    first = max(0, int(start * RATE))
    return first + int(np.argmin(env[first : int(end * RATE)]))


# ---- the loudspeakers ----


def arena(x):
    """One voice in, two ears out: a chest three times the size, a compressor that never lets go, amplifiers close to their
    limit, and an arena that answers from both sides and blooms in the pauses."""
    tone = dsp.highpass(75) + dsp.peaking(330, -2, 0.9) + dsp.peaking(1400, -2, 1.0) + dsp.peaking(3200, 4, 0.8)
    x = _calm_hisses(_even(dsp.filtered(x, tone + dsp.shelf(7500, 2, True))))
    chest = _even(_octave_below(x)) * dsp.gain(-9)
    ribs = _even(_pressed(dsp.filtered(x, 2 * dsp.highpass(95) + 2 * dsp.lowpass(260)), floor=-34)) * dsp.gain(-5)
    x = 0.3 * x + 0.7 * _even(_pressed(x, floor=-28)) + chest + ribs
    voice = forge.driven(x / forge.loudest(x), 7)
    n = len(voice) + int(RING * RATE)
    # The hall is held back while he shouts and let go when he breathes.
    open_mouth = np.clip((dsp.envelope(np.pad(voice, (0, n - len(voice))), 0.05) + 24) / 18, 0, 1)
    held = dsp.gain(-5 * dsp.moving_mean(open_mouth, 0.08 * RATE))
    ears = []
    for seed, echoes in enumerate(ECHOES):
        far = _echoes(voice, echoes, n) + _hall(voice, n, seed)
        ear = far * held * dsp.gain(3)
        ear[: len(voice)] += voice
        ears.append(ear)
    return dsp.fade_out(np.stack(ears), 0.25)


def _even(x):
    """Brings the spoken parts, not the pauses, to the same level."""
    env = dsp.envelope(x, 0.02)
    loud = env > np.percentile(env, 97) - 25
    return x / (np.sqrt(np.mean(x[loud] ** 2)) + 1e-9) * 0.16


def _calm_hisses(x):
    """Overdrive makes every S scream: takes them down first."""
    hiss = dsp.filtered(x, dsp.highpass(5200) + dsp.highpass(5200))
    over = dsp.envelope(hiss, 0.008) - dsp.envelope(x, 0.05) + 9
    return x - hiss * (1 - dsp.gain(-np.clip(over, 0, 7)))


def _pressed(x, floor=-24.0, ratio=8.0, attack=0.0015, release=0.08):
    """A compressor that shuts within a millisecond and opens slowly."""
    block = 24
    peaks = np.abs(np.pad(x, (0, -len(x) % block))).reshape(-1, block).max(axis=1)
    down, up = np.exp(-block / RATE / attack), np.exp(-block / RATE / release)
    follower = np.empty_like(peaks)
    level = 0.0
    for i, peak in enumerate(peaks):
        level = peak + (level - peak) * (down if peak > level else up)
        follower[i] = level
    level = dsp.db(np.interp(np.arange(len(x)), np.arange(len(follower)) * block + block / 2, follower))
    return x * dsp.gain(-np.maximum(0, level - floor) * (1 - 1 / ratio))


def _octave_below(x):
    """The note of the voice at half its speed, from the angle of the wave."""
    low = dsp.filtered(x, 2 * dsp.highpass(85) + 2 * dsp.lowpass(300))
    size = dsp._fast_size(len(low) + 4096)
    half = np.zeros(size)
    half[0], half[1 : size // 2], half[size // 2] = 1, 2, 1
    turning = np.fft.ifft(np.fft.fft(low, size) * half)[: len(low)]
    return dsp.filtered(np.abs(turning) * np.cos(np.unwrap(np.angle(turning)) / 2), dsp.lowpass(170))


def _echoes(x, echoes, length):
    source = dsp.filtered(x, dsp.highpass(350) + dsp.lowpass(4200))
    y = np.zeros(length)
    for seconds, decibels in echoes:
        late = int(seconds * RATE)
        y[late : late + len(x)] += source * dsp.gain(decibels)
    return y


def _hall(x, length, seed, seconds=0.9, decibels=-20.0):
    """Noise that dies away is what a big room answers."""
    time = np.arange(int(seconds * RATE)) / RATE
    answer = np.random.default_rng(seed).standard_normal(len(time)) * np.exp(-6.9 * time / seconds)
    answer[: int(0.018 * RATE)] = 0
    answer = dsp.filtered(answer, dsp.highpass(300) + dsp.lowpass(3800))
    size = dsp._fast_size(len(x) + len(answer))
    wet = np.fft.irfft(np.fft.rfft(x, size) * np.fft.rfft(answer / np.sqrt(np.sum(answer**2)), size), size)
    return np.pad(wet, (0, max(0, length - size)))[:length] * dsp.gain(decibels)
