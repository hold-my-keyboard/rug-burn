"""The raw takes: what was generated, for which sound, and what each looks like in numbers."""

import json
import subprocess

import numpy as np

import dsp
from catalog import SOUNDS
from fetch import RAW, ROOT, TAKES

# The connector shortens the prompts in its lists to 200 characters.
LISTED = 190
# What the models on this computer made, see generate.py: the files lie in the Faber workspace, and beside them the list.
WORKSPACE = ROOT / "music" / "faber-workspace"
MADE = WORKSPACE / "Audio" / "SFX" / "takes" / "takes.json"
# Songs from Suno: `<id>.wav`, a list of them, and every instrument of a song as `stems/<id>/<instrument>.wav`.
SUNO = RAW / "suno"


def made():
    """The takes of generate.py by their id: `sound`, `prompt`, `model`, `seed` and `file`, a path in the workspace."""
    return json.loads(MADE.read_text()) if MADE.exists() else {}


def everything():
    """All generations by their id: the words they were made from, model and date, and the maker if it was not ElevenLabs."""
    info = {**(json.loads(TAKES.read_text()) if TAKES.exists() else {}), **made()}
    songs = SUNO / "songs.json"
    for song in json.loads(songs.read_text())["songs"] if songs.exists() else ():
        info[song["id"]] = {
            "maker": "Suno",
            "model": song["model"],
            "date": song["date"][:10],
            "prompt": song["style"],
        }
    return info


class Shelf:
    """All downloaded generations, found by the sound that asked for them."""

    def __init__(self):
        self.info = everything()
        self.by_prompt = {}
        for ident, take in sorted(self.info.items()):
            if "file" in take or (RAW / f"{ident}.mp3").exists():
                self.by_prompt.setdefault(take["prompt"][:LISTED], []).append(ident)

    def prompt(self, sound, ident):
        """What was asked for, in full."""
        listed = self.info[ident]["prompt"][:LISTED]
        return next((p for p in sound.prompts if p[:LISTED] == listed), listed)

    @staticmethod
    def find(parts):
        """Sounds whose name contains one of the parts, or equals it when it ends with `!`."""
        if not parts:
            return SOUNDS
        return [s for s in SOUNDS if any(s.name == p[:-1] if p.endswith("!") else p in s.name for p in parts)]

    def takes_of(self, sound):
        """Generation ids, without the rejected ones."""
        found = [t for prompt in sound.prompts for t in self.by_prompt.get(prompt[:LISTED], [])]
        chosen = [t.split("#")[0] for t in sound.takes]
        found += [t for t in chosen if t in self.info and t not in found]
        return [t for t in found if t not in sound.reject]

    def wave(self, ident, band=()):
        """The decoded take, kept on disk because decoding a thousand files takes a while. A song from Suno can be had with
        only a few of its instruments, `band`."""
        if band:
            return sum(dsp.load(SUNO / "stems" / ident / f"{instrument}.wav") for instrument in band)
        if (SUNO / f"{ident}.wav").exists():
            return dsp.load(SUNO / f"{ident}.wav")
        if "file" in self.info.get(ident, ()):
            return dsp.load(WORKSPACE / self.info[ident]["file"])
        store = RAW / "decoded" / f"{ident}.npy"
        if store.exists():
            return np.load(store).astype(np.float64)
        try:
            x = dsp.load(RAW / f"{ident}.mp3")
        except subprocess.CalledProcessError as error:
            raise SystemExit(f"{ident}.mp3 does not decode: {error.stderr.decode()[:200]}")
        store.parent.mkdir(exist_ok=True)
        np.save(store, x.astype(np.float32))
        return x

    @staticmethod
    def short_facts(x):
        env = dsp.envelope(x, 0.005)
        peak = int(np.argmax(env))
        start = onset(x)
        floor = np.percentile(env, 10)
        return f"a{(peak - start) / 48:.0f} f{floor - env[peak]:.0f} L{dsp.loudness_burst(x):.0f}"


def onset(x, below=26.0, reach=0.25):
    """Where the main event begins: back from its peak to where it was `below` dB quieter."""
    env = dsp.envelope(x, 0.001)
    peak = int(np.argmax(dsp.envelope(x, 0.003)))
    low = max(0, peak - int(reach * dsp.RATE))
    quiet = np.nonzero(env[low : peak + 1] < env[peak] - below)[0]
    return low + int(quiet[-1]) if len(quiet) else low
