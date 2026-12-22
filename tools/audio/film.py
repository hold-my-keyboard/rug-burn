#!/usr/bin/env python3
"""Puts one tune under a film that was cut together from several matches.

    tools/audio/film.py IN.mp4 OUT.mp4 [--tune match_hot] [--level -4] [--go SECONDS]

The music of a match is quiet and jumps at every cut. This lays one unbroken tune under the whole film: sneaky while
the motors wait on the grid, the full band exactly on "GO" (found in the sound by itself, `--go` says it by hand, a film
without one starts with the full band), and its last chord falls on a first beat just before the picture has gone.
Loud moments of the game push the tune down a little. The picture is copied, not computed again.
"""

import argparse
import subprocess
import tempfile

import numpy as np

import dsp
import heard
import vorbis
from manifest import ASSETS, read_manifest

RATE = dsp.RATE
BAR = 4 * 60 / 132 * RATE
# Four bars are once through the chords, so whole rounds of them end where the tune is at home.
ROUND = 4 * BAR
# Seconds that the last chord needs to ring.
RING = 1.1
# How far the tune lies under the band before "GO", dB.
WAITING = -7.0
# The game may push the tune down by this much, dB, and how much louder than usual it is by then.
PUSH, LOUD = 5.0, 7.0
CEILING = -1.5


def go_signal(path, seconds):
    """When the start signal sounds, or None. It is the only sound that the mixer always plays at its own pitch."""
    heard._open(path)
    takes = read_manifest()["game/go"]["takes"]
    _, _, fit, at, _ = max((heard.look(("game/go", take["file"])) for take in takes), key=lambda f: f[2])
    return at if fit >= heard.SURE and at < 0.6 * seconds else None


def tune(name, size, from_bar=0.0):
    """`size` samples of an endless tune."""
    wave = vorbis.read(ASSETS / "music" / f"{name}.ogg")
    index = (np.arange(size) + round(from_bar * BAR)) % wave.shape[-1]
    return wave[:, index]


def under(size, start, name):
    """The whole track: waiting, the band from `start` on, the last chord."""
    room = size - start - RING * RATE
    rounds = max(1, int(room // ROUND))
    # Not whole rounds in a short film: at least whole bars.
    last = start + (rounds * ROUND if room >= ROUND else max(1, room // BAR) * BAR)
    last = int(round(last))
    band = tune(name, size - start)
    # The last beat rings and dies, whatever the band wants to play after it.
    after = np.arange(size - last) / RATE
    band[:, last - start :] *= np.exp(-np.maximum(after - 0.35, 0) * 4.5)
    track = np.zeros((2, size))
    track[:, start:] = dsp.fade_in(band, 0.004)
    if start > 0.5 * RATE:
        # The same bar lines as the band: it is on a first beat when the signal comes.
        before = tune("match_calm", start, from_bar=-start / BAR % 64)
        track[:, :start] = dsp.fade_out(dsp.fade_in(before, 0.4), 0.01) * dsp.gain(WAITING)
    return track, last


def pushed(game):
    """Gain for the tune: down while the game is louder than usual, back within half a second."""
    env = dsp.envelope(dsp.filtered(dsp.to_mono(game), dsp.highpass(120)), 0.12)
    over = np.clip((env - np.percentile(env, 50)) / LOUD, 0, 1)
    slow = dsp.moving_mean(over, 0.35 * RATE)
    return dsp.gain(-PUSH * slow)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("film")
    parser.add_argument("out")
    parser.add_argument("--tune", default="match_hot")
    parser.add_argument("--level", type=float, default=-4.0, help="dB on top of the file of the tune (-17 LUFS)")
    parser.add_argument("--go", type=float, help="when the band starts, seconds")
    asked = parser.parse_args()

    game = dsp.load(asked.film)
    seconds = game.shape[-1] / RATE
    go = asked.go if asked.go is not None else go_signal(asked.film, seconds)
    track, last = under(game.shape[-1], int((go or 0.0) * RATE), asked.tune)
    # The film fades out, and the tune with it.
    track = track * pushed(game) * dsp.gain(asked.level)
    both = dsp.limit(game + track, CEILING)
    with tempfile.NamedTemporaryFile(suffix=".f32") as raw:
        raw.write(both.T.astype(np.float32).tobytes())
        raw.flush()
        command = [
            "ffmpeg", "-v", "error", "-nostdin", "-y", "-i", asked.film, "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", raw.name,
            "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "256k", "-movflags", "+faststart", asked.out,
        ]  # fmt: skip
        subprocess.run(command, check=True)
    began = f"band from GO at {go:.2f} s" if go is not None else "no GO found, band from the start"
    print(
        f"{asked.out}: {seconds:.1f} s, {began}, last chord at {last / RATE:.2f} s; game {dsp.loudness_steady(game):.1f} LUFS, "
        f"tune {dsp.loudness_steady(track):.1f}, together {dsp.loudness_steady(both):.1f}, peak {dsp.true_peak(both):.1f} dBTP"
    )


if __name__ == "__main__":
    main()
