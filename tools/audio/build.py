#!/usr/bin/env python3
"""Makes `assets/audio` from the raw takes.

    tools/audio/build.py [NAME_PART ...]    cut the best takes of these sounds (all without a name)
    tools/audio/build.py --list             what is there and what is missing
    tools/audio/build.py --drop NAME_PART   take these sounds out again

For every sound it cuts all takes, ranks them by their faults and by how well they fit the others, writes the best
ones as Ogg Vorbis, decodes them again and measures. `assets/audio/manifest.ron` gets the result. Takes named in the
catalogue go first, rejected ones never.
"""

import os
import re
import sys
from collections import Counter
from concurrent.futures import ProcessPoolExecutor

import numpy as np

import cut
import dsp
import layers
import vorbis
from catalog import SOUNDS
from catalog.model import ENDLESS, HIT, STEREO, TAPE, TRACK, VOICE
from cut import USABLE
from manifest import ASSETS, read_manifest, write_manifest
from takes import Shelf, everything

# Somebody works and plays on this computer.
WORKERS = 6
# Highest point of the wave in the finished file, dBTP.
PEAK_LIMIT = -1.05
# Speeds of variations that are made from another take. The mixer itself changes the speed of every shot by a few percent.
APART = (0.88, 1.14, 0.79, 1.26)
# Groups whose missing variations are made out of two takes each: no tunes and no signals.
VARIED = {"Engine", "Ground", "Impact", "Weapon"}
# Vorbis quality of one-shots and speech; endless sounds start higher, see `encode`.
QUALITY = 5


# ---- choosing ----


def candidates(sound, shelf):
    """Every usable event of every take, cut: [(label, Cut)]."""
    result = []
    only = sound.cut.get("only", False)
    ids = [t.split("#")[0] for t in sound.takes] if only or len(sound.takes) >= sound.want else shelf.takes_of(sound)
    for ident in dict.fromkeys(ids):
        raw = shelf.wave(ident, sound.cut.get("band", ()))
        stretches = sound.cut.get("stretches", {}).get(ident)
        if stretches:
            result += [(f"{ident}@{part[0]:g}", cut.cut(sound, raw, stretch=part, take=ident)) for part in stretches]
            continue
        single = sound.cut.get("single", False)
        # Of a take that was chosen by ear, only its strikes are known to be good, not what comes after them.
        more = sound.kind == HIT and sound.want > 1 and (single or not only)
        for event in range((8 if single else 3) if more else 1):
            label = f"{ident}#{event + 1}" if event else ident
            if label in sound.reject:
                continue
            piece = cut.cut(sound, raw, event, take=ident)
            if piece.faults >= 99:
                break
            if event:
                piece.blame(0.2 if single else 0.7, "later event")
            result.append((label, piece))
    return result


def ranked(sound, found):
    """Best first: few faults, and close to what most takes sound like."""
    if len(found) > 2:
        shapes = np.array([dsp.bands(p.wave if p.wave.ndim == 1 else p.wave.mean(axis=0))[0] for _, p in found])
        shapes = np.maximum(shapes - shapes.max(axis=1, keepdims=True), -50)
        middle = np.median(shapes, axis=0)
        for (_, piece), shape in zip(found, shapes):
            far = float(np.mean(np.abs(shape - middle)))
            if far > 6:
                piece.blame((far - 6) / 4, f"unlike the others {far:.0f}")
    if sound.want > 1 and len(found) > 2 and sound.kind not in ENDLESS:
        loud = np.array([cut.measured(sound, p.wave) for _, p in found])
        for (_, piece), level in zip(found, loud - np.median(loud)):
            if level < -3:
                piece.blame((-3 - level) / 2, f"{level:.0f}dB")
    chosen = {name: i for i, name in enumerate(sound.takes)}
    left, result, used = list(found), [], Counter()
    while left:
        # Several events of one take are more alike than events of different takes.
        best = min(left, key=lambda f: (chosen.get(f[0], 99), f[1].faults + 0.8 * used[f[0].split("#")[0]]))
        left.remove(best)
        result.append(best)
        used[best[0].split("#")[0]] += 1
    return result


def derived(sound, shelf, found):
    """More variations where too few takes are good: `borrow`, then two good takes played as one event, `id~0.94 + id~1.08`,
    or the good ones slower and faster, `id~0.88`."""
    only = sound.cut.get("only", False)
    good = [label for label, piece in found if (only or piece.faults < USABLE) and "@" not in label]
    way = sound.cut.get("vary", "pairs" if sound.group in VARIED else False)
    if not good or not way or sound.kind in ENDLESS or sound.want < 3:
        return []
    more = []
    missing = lambda: sound.want - len(good) - len(more)
    # Takes of a similar sound are more different than anything made of its own.
    for ident, speed in sound.cut.get("borrow", ()):
        piece = cut.cut(sound, shelf.wave(ident), 0, speed, take=ident)
        if missing() > 0 and piece.faults < USABLE:
            more.append((f"{ident}~{speed}", piece))
    if way == "pairs" and missing() > 0:
        for pair in layers.pairs(sound, shelf, good):
            more.append(pair)
            if missing() <= 0:
                break
    for turn in range(len(APART)):
        for i, label in enumerate(good):
            speed = APART[(turn + i) % len(APART)]
            ident, event, _ = layers.taken_apart(label)
            if missing() > 0 and len(good) + len(more) < 5:
                piece = cut.cut(sound, shelf.wave(ident), event, speed, take=ident)
                if only or piece.faults < USABLE + 1:
                    more.append((f"{label}~{speed}", piece))
    return more


def evened(sound, pieces):
    """Variations of one sound must not differ in loudness: brings the louder ones down to the quietest."""
    if len(pieces) < 2 or sound.kind in ENDLESS or sound.kind == VOICE:
        return
    loud = [cut.measured(sound, piece.wave) for _, piece, _, _ in pieces]
    for (_, piece, _, _), level in zip(pieces, loud):
        piece.wave = piece.wave * dsp.gain(min(0.0, min(loud) + 0.5 - level))


# ---- making ----


def encode(path, wave, endless):
    """Writes a file and reads it back. The codec bends the wave a little: where that would be heard at the seam of a
    loop or at the end of a short sound the quality goes up, and where it lifts a peak over the limit the sound is
    turned down. A dull loop that still clicks starts over at its quietest moment, where the codec has least to bend."""
    first = QUALITY + 1 if endless else QUALITY + 2 * (wave.shape[-1] < 0.5 * dsp.RATE)
    quality, moved = first, False
    while True:
        dsp.save_ogg(path, wave, quality)
        back = vorbis.read(path)
        if back.shape != wave.shape:
            raise SystemExit(f"{path}: {back.shape} came back, not {wave.shape}")
        over = dsp.true_peak(back) - PEAK_LIMIT
        rough = cut.seam_bend(back.mean(axis=0)) > 1.0 if endless else np.std(back[:, -48:]) > 0.004
        if over > 0:
            wave = wave * dsp.gain(-over - 0.05)
        elif rough and quality < 10:
            quality += 1
        elif rough and endless and not moved:
            height = dsp.moving_mean(np.abs(wave).max(axis=0), 48)
            wave = np.roll(wave, -int(np.argmin(height)), axis=1)
            quality, moved = first, True
        else:
            return back


def heard_everywhere(wave):
    """The share of the energy between 130 Hz and 9 kHz. A file with hardly any of it is a boom in headphones or a hiss,
    and nothing at all on small speakers, however loud the meter says it is."""
    power = np.abs(np.fft.rfft(wave.mean(axis=0))) ** 2
    freq = np.fft.rfftfreq(wave.shape[-1], 1 / dsp.RATE)
    return float(power[(freq > 130) & (freq < 9000)].sum() / max(power.sum(), 1e-12))


def generation(label):
    """The take behind a label: `#2` is its second event, `@1.5` the line at that second, `~0.88` a changed speed."""
    return re.split("[#@~]", label)[0]


def origin(sound, label):
    """Where a sound came from: the owner of the game needs this for the licence."""
    joined = [take for take, *_ in (*sound.cut.get("over", ()), *sound.cut.get("with", ()))]
    parts = [*label.split(" + "), *joined, *sound.cut.get("also", ()), *sound.cut.get("whir", ())[:1]]
    known = everything()
    made = [known[generation(part)] for part in parts]
    return {
        "maker": made[0].get("maker", "ElevenLabs"),
        "model": made[0]["model"],
        "date": max(take["date"] for take in made),
        "generation": " + ".join(parts),
    }


def make(name):
    """Runs in a worker: cuts, writes and measures one sound. Returns its manifest entry and a report line."""
    sound = next(s for s in SOUNDS if s.name == name)
    if sound.kind == VOICE:
        import speech

        pieces = speech.pieces(sound)
    elif sound.kind == TAPE:
        import motors

        pieces = motors.pieces(sound, Shelf()) if "tape" in sound.cut else []
    else:
        shelf = Shelf()
        found = ranked(sound, candidates(sound, shelf))
        prompt_of = lambda label: shelf.prompt(sound, generation(label))
        found = [f for f in found if f[1].faults < USABLE or f[0] in sound.takes]
        found += derived(sound, shelf, found)
        pieces = [(label, piece, prompt_of(label), None) for label, piece in found[: sound.want]]
        if "add" in sound.cut or "rain" in sound.cut:
            pieces = [(*layers.topped(sound, *p[:2], turn), *p[2:]) for turn, p in enumerate(pieces)]
        evened(sound, pieces)
    takes, report = [], []
    for old in list(ASSETS.glob(f"{name}.ogg")) + [p for p in ASSETS.glob(f"{name}_*.ogg") if re.fullmatch(r".*_\d+", p.stem) and p.stem.rsplit("_", 1)[0] == name.split("/")[-1]]:
        old.unlink()
    if not pieces:
        return name, None, "nothing usable"
    for i, (label, piece, prompt, text) in enumerate(pieces, 1):
        file = f"{name}_{i}.ogg" if sound.want > 1 else f"{name}.ogg"
        wave = np.atleast_2d(piece.wave)
        back = encode(ASSETS / file, wave, sound.kind in ENDLESS)
        takes.append({
            "file": file,
            "seconds": round(wave.shape[1] / dsp.RATE, 3),
            "frames": wave.shape[1],
            "channels": wave.shape[0],
            "loudness": round(cut.measured(sound, back if sound.kind in STEREO else back[0]), 1),
            "peak": round(dsp.true_peak(back), 1),
            "hz": round(piece.hz, 2) if piece.hz else None,
            "notes": piece.curve,
            "bars": sum(count for _, count, *_ in sound.cut["bars"]) if sound.kind == TRACK else None,
            "text": text,
            **origin(sound, label),
            "prompt": prompt,
        })  # fmt: skip
        if heard_everywhere(back) < 0.05:
            piece.notes.append("only deep bass or hiss")
        short = "+".join(part[:6] + part[len(generation(part)) :] for part in label.split(" + ")[:4])
        report.append(f"{short}:{piece.faults:.1f}{'(' + ', '.join(piece.notes) + ')' if piece.notes else ''}")
    entry = {"name": name, "group": sound.group, "loop": sound.kind in ENDLESS, "level": sound.level, "takes": takes}
    missing = f" WANTS {sound.want}" if len(takes) < sound.want else ""
    return name, entry, f"{len(takes)}{missing} " + " ".join(report)


def keep_whole_motors(entries):
    """A mixer needs all four loops of a motor, with rising notes: takes incomplete ones out."""
    for slug in sorted({name.split("/")[1] for name in entries if re.fullmatch(r"engine/\w+/(idle|low|mid|high)", name)}):
        names = [f"engine/{slug}/{speed}" for speed in ("idle", "low", "mid", "high")]
        notes = [entries[n]["takes"][0]["hz"] if n in entries else 0 for n in names]
        if all(notes) and all(b > a * 1.15 for a, b in zip(notes, notes[1:])):
            continue
        print(f"engine/{slug}: left out, notes {notes}")
        for name in names:
            for take in entries.pop(name, {}).get("takes", []):
                (ASSETS / take["file"]).unlink(missing_ok=True)


def finished(parts):
    """The files that are done, for sheet.py."""
    entries = read_manifest()
    for sound in Shelf.find(parts):
        for take in entries.get(sound.name, {}).get("takes", []):
            hz = f" {take['hz']}Hz" if take.get("hz") else ""
            facts = f"{take['seconds']:.2f}s {take['loudness']:.0f} p{take['peak']:.1f} {take['generation'][:6]}{hz}"
            label = take["file"].removesuffix(".ogg")
            yield {"label": label, "facts": facts}, vorbis.read(ASSETS / take["file"])


def main(parts):
    entries = read_manifest()
    if parts == ["--list"]:
        shelf = Shelf()
        for sound in SOUNDS:
            have = len(entries.get(sound.name, {}).get("takes", []))
            if have < sound.want:
                print(f"{sound.name}: {have} of {sound.want}, {len(shelf.takes_of(sound))} raw takes")
        print(len(entries), "of", len(SOUNDS), "sounds")
        return
    if parts[:1] == ["--drop"]:
        for sound in Shelf.find(parts[1:]):
            for take in entries.pop(sound.name, {}).get("takes", []):
                (ASSETS / take["file"]).unlink(missing_ok=True)
        write_manifest(entries)
        return
    wanted = Shelf.find(parts)
    if not parts and os.environ.get("SOUND_SET") != "film":
        # The announcer and the music of the matches have no takes in this set.
        wanted = [s for s in wanted if s.group not in ("Voice", "Music")]
    known = {s.name for s in SOUNDS}
    entries = {name: e for name, e in entries.items() if name in known}
    with ProcessPoolExecutor(WORKERS) as pool:
        for name, entry, report in pool.map(make, [s.name for s in wanted]):
            entries.pop(name, None)
            if entry:
                entries[name] = entry
            if entry or parts:
                print(f"{name}: {report}")
    keep_whole_motors(entries)
    write_manifest(entries)
    listed = {take["file"] for entry in entries.values() for take in entry["takes"]}
    for file in ASSETS.rglob("*.ogg"):
        if str(file.relative_to(ASSETS)) not in listed:
            file.unlink()
    size = sum(f.stat().st_size for f in ASSETS.rglob("*.ogg"))
    print(f"{len(entries)} sounds, {sum(len(e['takes']) for e in entries.values())} files, {size / 1e6:.1f} MB")


if __name__ == "__main__":
    main(sys.argv[1:])
