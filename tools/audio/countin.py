"""The four seconds of music before the green light, written down here note by note.

A generator does not hit the beat to the hundredth of a second, and this music must end exactly where the match and its
song begin. So only the sounds are recordings: a toy xylophone, snare drums, a guitar, the key of a wind-up toy. The
score is this file: 120 beats a minute, which puts "three, two, one" on a beat each. The game leaves out the first half
second. Toy box and stomp in the first bar, a galloping guitar and a drum roll in the second, a breath, one last blow,
and the band is there.
"""

import numpy as np

import cut
import dsp
import forge

RATE = dsp.RATE
SECONDS = 4.0
SIZE = int(SECONDS * RATE)
SIXTEENTH = 0.125
# Everything holds its breath from here to there, and there the last blow falls.
BREATH = (3.655, 3.742)
BLOW = 3.75
# Low E of a guitar and the notes above it, in semitones.
LOW_E = 41.2
NOTES = {"E": 0, "G": 3, "A": 5, "Bb": 6, "B": 7, "D": 10, "Eb": 11, "low D": -2}
# The toy plays these at the given sixteenths; from the second bar on it doubles them an octave higher.
MOTIF = [
    (4, "E"), (6, "E"), (7, "G"), (8, "E"), (10, "A"), (11, "Bb"), (12, "A"), (14, "G"), (15, "low D"),
    (16, "E"), (17, "E"), (18, "G"), (19, "E"), (20, "A"), (21, "Bb"), (22, "A"), (23, "G"),
    (24, "E"), (25, "G"), (26, "A"), (27, "Bb"), (28, "B"), (29, "D"), (30, "Eb"),
]  # fmt: skip
# Bass and guitar gallop: an eighth and two sixteenths to every beat.
GALLOP = [
    (16, "E"), (18, "E"), (19, "E"), (20, "E"), (22, "E"), (23, "E"), (24, "G"), (26, "G"), (27, "G"), (28, "A"), (29, "A"),
]  # fmt: skip
# Where single palm-muted chords lie in the guitar takes, seconds, and where one rings.
MUTED = [("DWR55hhsPtx5PfGRG5Dh", 0.351), ("mVtqE9LBIJB7rLX2Le1h", 1.161), ("DWR55hhsPtx5PfGRG5Dh", 2.246)]
RINGING = ("fCGXWz0FYH0BPGTcZm6o", 0.281)
# Takes of which a whole stretch is played: (take, its second, where that lies in the piece).
XYLOPHONE = ("QfscCUptFTLE7URWi1WX", 0.04, 0.5)
SNARE = ("N21l4IhRL2cA5YY31Mho", 0.486, 0.5)
MACHINE_SNARE = ("nyVmtu1u0gD9LvMHZAdh", 0.11, 0.5)
RISER = ("xIr1mmDVZgrZlVYGrEaH", 0.0, 0.0)
KEY = ("3YQA5nayL6Z9pLQ4ndLT", 0.3, 0.0)
CYMBAL = "mUSeip6ppfZ9hoV8Fyh5"
BOOM = ("iEW7NqZIJWmqVsBQlorh", 0.03)
LAST_STROKE = 3.6


def pieces(sound, shelf):
    """[(label, Cut, prompt, None)] like the others."""
    piece = cut.Cut(score(shelf))
    cut.level(sound, piece)
    takes = [ident for ident, *_ in (XYLOPHONE, SNARE, MACHINE_SNARE, *MUTED, RINGING, RISER, KEY, (CYMBAL,), BOOM)]
    return [(" + ".join(dict.fromkeys(takes)), piece, sound.prompts[0], None)]


def score(shelf):
    """The whole piece, [2, samples]."""
    music = _toy(shelf) * _curve([(0, -7.5), (2, -6.5), (3.75, -4.5)])
    music += _stomp() * dsp.gain(-3) + _bass() * dsp.gain(-7) + _snares(shelf) + _guitar(shelf)
    music += _stretch(shelf, *RISER) * _curve([(0, -26), (2, -18), (3.75, -10)])
    music += _stretch(shelf, *KEY) * dsp.gain(-14)
    times = np.arange(SIZE) / RATE
    holding = np.interp(times, [BREATH[0], BREATH[0] + 0.008, BREATH[1] - 0.004, BREATH[1]], [1, 0, 0, 1])
    music = music * holding + _swell(shelf) + _blow(shelf)
    top = forge.loudest(music.mean(axis=0))
    music = np.stack([dsp.filtered(_hotter(ear / top, 6), dsp.highpass(20)) for ear in music])
    return dsp.fade_out(music, 0.012)


# ---- players ----


def _toy(shelf):
    """A real toy xylophone for the chatter, a drier one made here for the tune, both through a sampler turned up too far."""
    chatter = _stretch(shelf, *XYLOPHONE)
    level = dsp.envelope(chatter.mean(axis=0), 0.03)
    chatter = chatter * dsp.gain(dsp.moving_mean(np.clip(-14 - np.maximum(level, -34), -8, 14), 0.03 * RATE))
    tune = np.zeros((2, SIZE))
    for step, note in MOTIF:
        hz = 16 * LOW_E * _up(note)
        bar = _struck(2 * hz) + 0.7 * _struck(hz) if step >= 16 else _struck(hz)
        side = 0.9 if step % 2 else 1.0
        _put(tune, np.stack([bar * side, bar * (1.9 - side)]), step * SIXTEENTH)
    return _normal(_hot(_normal(chatter), 12, 12_000) + _hot(_normal(tune), 12, 11_025))


def _struck(hz):
    """One bar of a toy xylophone: a few overtones that do not fit together, and the tick of the mallet."""
    times = np.arange(int(0.45 * RATE)) / RATE
    tones = [(1, 1, 0.22), (2.76, 0.55, 0.1), (5.4, 0.35, 0.05), (8.93, 0.2, 0.025)]
    wave = sum(a * np.sin(2 * np.pi * hz * r * times) * np.exp(-times / d) for r, a, d in tones if hz * r < 16_000)
    return wave + 0.25 * np.random.default_rng(3).standard_normal(len(times)) * np.exp(-times / 0.0018)


def _stomp():
    """A kick drum on every beat, on every eighth from the second bar on."""
    wave = np.zeros((2, SIZE))
    for step in (0, 4, 8, 12, *range(16, 30, 2)):
        _put(wave, _kick() * (1.0 if step % 4 == 0 else 0.68), step * SIXTEENTH)
    return _normal(wave)


def _kick():
    times = np.arange(int(0.3 * RATE)) / RATE
    hz = 46 + 150 * np.exp(-times / 0.022)
    body = np.tanh(2.4 * np.sin(2 * np.pi * np.cumsum(hz) / RATE) * np.exp(-times / 0.09))
    return body + 0.35 * np.random.default_rng(1).standard_normal(len(times)) * np.exp(-times / 0.004)


def _bass():
    """Fuzz bass."""
    wave = np.zeros((2, SIZE))
    for step, note in [(8, "E"), (12, "E"), *GALLOP]:
        times = np.arange(int((0.2 if step % 4 == 0 else 0.11) * RATE)) / RATE
        hz = LOW_E * _up(note)
        saw = sum(np.sin(2 * np.pi * hz * k * times + k) / k for k in range(1, 60))
        saw = saw + 0.6 * sum(np.sin(2 * np.pi * hz * 2.005 * k * times + k) / k for k in range(1, 60))
        _put(wave, dsp.fade_out(dsp.fade_in(np.tanh(1.6 * saw), 0.003), 0.02), step * SIXTEENTH)
    return _normal(np.stack([dsp.filtered(ear, dsp.lowpass(1900)) for ear in wave]))


def _guitar(shelf):
    """Two of them, left and right, on the bass line; one ringing chord to "three" and to the beat after it."""
    wave = np.zeros((2, SIZE))
    ringing = _piece(shelf, *RINGING, 0.42)
    for step in (8, 12):
        _put(wave, ringing * dsp.gain(-4), step * SIXTEENTH)
    chords = [_piece(shelf, *place, 0.24) for place in MUTED]
    for i, (step, note) in enumerate(GALLOP):
        for ear in (0, 1):
            long = int((0.23 if step % 4 == 0 else 0.12) * RATE)
            chord = dsp.resampled(chords[(i + ear) % len(chords)], _up(note))[:, :long]
            both = np.zeros_like(chord)
            both[ear], both[1 - ear] = chord.mean(axis=0), 0.25 * chord.mean(axis=0)
            _put(wave, dsp.fade_out(both, 0.015), step * SIXTEENTH)
    return np.stack([_hotter(ear, 8) for ear in _normal(wave)]) * _curve([(0, -5), (2, -5), (3.6, 0)])


def _snares(shelf):
    """A drummer who gets louder, and a drum machine that doubles its speed."""
    drummer = _stretch(shelf, *SNARE)
    level = dsp.envelope(drummer.mean(axis=0), 0.25)
    drummer = np.stack([_hotter(ear, 8) for ear in _normal(drummer * dsp.gain(np.clip(-0.6 * (level + 12), 0, 16)))])
    wave = drummer * _curve([(0, -30), (0.5, -20), (2, -9), (3.6, -1)])
    return wave + _stretch(shelf, *MACHINE_SNARE) * _curve([(0, -40), (0.5, -26), (2, -15), (3.6, -6)])


def _swell(shelf):
    """A cymbal played backwards into the breath before the drop."""
    take = shelf.wave(CYMBAL)
    peak = int(np.argmax(dsp.envelope(take.mean(axis=0), 0.02)))
    long = min(peak, int(1.2 * RATE))
    wave = np.zeros((2, SIZE))
    wave[:, SIZE - long :] = take[:, peak - long : peak]
    return _normal(wave) * _curve([(0, -60), (2.8, -30), (3.75, -14), (4, -5)])


def _blow(shelf):
    """Everybody at once, with two sticks that do not quite land together."""
    wave = np.zeros((2, SIZE))
    ident, second, at = SNARE
    stroke = _piece(shelf, ident, LAST_STROKE - 0.008, 0.2)
    _put(wave, stroke * dsp.gain(-7), BLOW - 0.026)
    _put(wave, stroke, BLOW)
    _put(wave, _normal(np.stack([_kick()] * 2)) * dsp.gain(-1), BLOW)
    _put(wave, _piece(shelf, *BOOM, 0.24) * dsp.gain(-3), BLOW)
    _put(wave, _hot(dsp.resampled(_piece(shelf, *RINGING, 0.34), _up("B")), 8) * dsp.gain(-5), BLOW)
    return wave * dsp.gain(1.5)


# ---- helpers ----


def _up(note):
    return 2 ** (NOTES[note] / 12)


def _stretch(shelf, ident, second, at):
    """A take from its given second on, laid into the piece."""
    wave = np.zeros((2, SIZE))
    _put(wave, shelf.wave(ident)[:, int(second * RATE) :], at)
    return _normal(wave)


def _piece(shelf, ident, second, seconds):
    """A single stroke out of a take."""
    begin = int(second * RATE)
    return dsp.fade_out(dsp.fade_in(_normal(shelf.wave(ident)[:, begin : begin + int(seconds * RATE)]), 0.003), 0.06)


def _put(wave, part, at):
    """Adds a mono or stereo part from second `at` on."""
    begin = int(round(at * RATE))
    long = min(SIZE - begin, part.shape[-1])
    wave[:, begin : begin + long] += part[..., :long]


def _curve(points):
    """A level that moves through [(second, dB), ...]."""
    return dsp.gain(np.interp(np.arange(SIZE) / RATE, *zip(*points)))


def _normal(wave):
    return wave / (forge.loudest(wave.mean(axis=0)) + 1e-9)


def _hot(wave, decibels, rate=None):
    """Through a sampler of 1990, and that into an amplifier."""
    return np.stack([_hotter(ear + (0.7 * forge.sampled(ear, rate) if rate else 0), decibels) for ear in wave])


def _hotter(ear, decibels):
    return forge.driven(ear, decibels)
