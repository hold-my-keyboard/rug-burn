"""Turns a raw take into a finished sound: finds the event, cuts it, closes loops, sets the loudness.

Options a sound may carry in the catalogue (all optional):
    several     True: more than one strike belongs to the sound
    longest     cut off after this many seconds
    fade        length of the fade at the end, seconds
    fall        (seconds, dB per second): that long after it got loud, a one-shot must begin to die away at least that
                fast, with everything `add` lays over it. Blasts that stay loud run into each other when several cars
                fight
    below       dB under the peak where the event begins (HIT) or counts as heard (WHOLE)
    reach       how far before its peak an event may begin, seconds
    lead        dB: a WHOLE sound begins with its first strike that is at most this much weaker than its strongest;
                quieter things before it are cut off (12 without this option)
    single      True: the take rattles, bounces or fires several times, and every strike of it is an event of its own
    join        with `single`: strikes that follow within this many seconds belong together (see JOIN)
    low, high   cut everything below / above, Hz
    tilt        [(hz, dB), ...] shelves: hz < 700 lifts the lows, else the highs
    vary        how missing variations are made: "pairs" plays two good takes as one event (layers.py), "copies" plays
                a good one slower or faster, for things with a clear tone, False leaves them out
    borrow      [(take, speed), ...]: takes of similar sounds that fill up missing variations before `vary` does
    add         [(sound, seconds later, dB, speed), ...]: lays a take of these sounds over every variation
    rain        {seconds, drops, things, bed}: single hits of small things raining down over the take, see layers.py
    stretches   {take: [(from, to), ...]}: a long take that holds several sounds, one for each stretch, `id@from`
    clean       dB: turns the steady noise under a take down
    speed       play faster (2 = an octave up) before cutting
    spin        [(seconds, speed), ...]: makes a motor that starts or stops out of a steady whir
    length      wanted length of a loop, seconds
    without     [(from, to), ...]: seconds of the take of a loop that are left out
    until       use only this many seconds of the take of a loop, because something else happens later
    blend       crossfade at the seam of a loop, seconds
    texture     True: the take has gaps or swells; lays pieces of its full parts over each other instead
    also        more takes for a `texture`
    thick       a `texture` of this many layers, for sounds that are too thin
    calm        how far a single tick in a loop may stand out from the rest, dB (see CALM)
    flat        how much of the level changes inside a loop are evened out, 0..1
    note        a motor, or another loop with a clear tone: brings it to this many Hz and takes out the wobble
    wide        how far from there the take may be, octaves
    own         a motor: the note an ear hears in the take, Hz; it is then played as much faster as `note` needs
    track       where to follow the note of such a take, when its loud whine is a multiple of a deeper note
    body        how much of its colour a take keeps when `own` changes its speed, 0..1 (0.6)
    held        a motor whose note moves: (from, to, [(second, Hz), ...]) of the take; it is read at such a speed that it
                stays at `note`
    with        [(take, its own note, dB), ...]: more takes of the same motor under it, at the same note
    lope        0..1, how much weaker every second beat of a motor gets; the note is an octave lower then
    bpm, bars   music: the tempo, and the stretches that make the loop: [(first bar, number of bars), ...]. Music with
                an end is cut on these bars, too, so that it can lead into something that begins on the next one. A take
                that does not begin on a beat or keeps a tempo of its own: [(second, number of bars, tempo there), ...]
    band        music from Suno: only these instruments of the song
    over        music: other takes over it: [(take, bars, dB, [(beats later, dB) of quieter copies]), ...]
    whir        (take, dB): lay the single ticks of a take out at `note` per second over the whir of this one
    snap, crack, boom, scoop, bright, grit, sampler
                makes a polite recording hit like an arcade machine, see forge.py. With `add` it works on everything
                laid together
    punch       a set of these, see model.py
    plain       takes that are better without the punch
    only        True: no other takes than the named ones, although they are fewer than the wanted variations
"""

from dataclasses import dataclass, field

import numpy as np

import dsp
import forge
import music
import pitch
from catalog.model import ENDLESS, ENGINE, HIT, PLACE, RISE, STEREO, TRACK, WHOLE
from takes import Shelf

RATE = dsp.RATE

# LUFS in the file, per group: (one-shots by their loudest 0.4 s, endless sounds by their average).
TARGET = {
    "Engine": (-17.0, -20.0),
    "Ground": (-18.0, -22.0),
    "Impact": (-16.0, -21.0),
    "Weapon": (-16.0, -20.0),
    "Game": (-18.0, -23.0),
    "Interface": (-20.0, -24.0),
    "Place": (-24.0, -30.0),
    "Voice": (-16.0, -16.0),
    "Music": (-17.0, -17.0),
}
# Highest point of the wave before encoding; Vorbis adds a little.
CEILING = -1.6
# How far peaks may be pressed down to reach the loudness of the group, dB.
SQUEEZE = {"Impact": 5.0, "Weapon": 5.0, "Voice": 7.0, "Engine": 4.0}
RUMBLE_HZ = 25.0
# Takes with more faults than this are left out.
USABLE = 5.0
# Two knocks this close together, seconds, are one to the ear: `single` does not cut between them, or a light hit is
# nothing but a tick.
JOIN = {"hit/" + thing: 0.11 for thing in "metal plastic wood block brick glass pencil tin domino ball".split()}
JOIN["weapon/nail"] = 0.07
# How far single ticks may stand out from the busiest twentieth of loops that are driven on for minutes, dB.
CALM = {"roll": 3.0, "skid": 3.0, "scrape": 3.0, "engine": 2.0}
# A motor is heard all the time: shorter loops than this, seconds, are a rhythm. Many takes hold their note for two
# seconds only; their loops are laid out of pieces in changing order.
MOTOR_SECONDS = 5.0
# A one-shot ends where it is this far under its top for good, dB. The game has 18 voices for one-shots, and hits and shots
# come in dozens: a second of nearly nothing after each of them takes the voice away from the next one.
TAIL = {"Impact": 46.0, "Weapon": 46.0}


# How much energy a one-shot may have in all, dB against its loudest eighth of a second, by which the game levels it. A
# sound with a long body is no louder on its own, but in a fight dozens of them lie on top of each other and bury the rest.
BODY = {"Impact": 2.5, "Weapon": 2.5, "Ground": 1.5}
BODIES = {
    "explosion/medium": 3.2, "explosion/large": 4.2, "explosion/debris": 3.5, "explosion/sub": 5.0, "wreck/big": 4.2,
    "weapon/missile_bang": 3.0, "weapon/mine_bang": 3.0, "weapon/cannon_tail": 6.0, "weapon/missile_launch": 4.0,
    "weapon/emp_pulse": 4.0, "weapon/emp_charge": 9.0, "weapon/oil_ignite": 4.0, "weapon/overheat": 5.0, "prop/domino_run": 7.0,
    "prop/bricks_tumble": 5.0, "prop/blocks_tumble": 5.0, "wreck/hubcap": 5.0, "weapon/sentry_unfold": 5.0,
    "weapon/sentry_expire": 5.0, "weapon/gatling_up": 6.0, "weapon/gatling_down": 6.0, "weapon/ready": 5.0,
    "weapon/missile_lock": 6.0, "weapon/mine_arm": 5.0, "weapon/rail_fizzle": 5.0,
    # Of the car itself, and what happens to it in a fight.
    "boost/start": 4.0, "boost/end": 3.0, "engine/blowoff": 3.0, "engine/air_brake": 3.0, "engine/backfire": 2.5,
    "engine/pops": 2.5, "engine/shift": 2.0, "engine/hop": 3.0, "engine/flip": 4.0, "engine/hitch": 3.5,
    "hydraulics/grab": 3.0, "hydraulics/throw": 3.5, "hydraulics/release": 3.0, "hydraulics/claw_fire": 3.0,
    "hydraulics/claw_catch": 3.0, "hydraulics/stop": 2.5, "game/spawn": 4.0, "game/put_back": 3.5, "game/shield_hit": 2.0,
    "game/booster_pad": 4.0, "hit/kill": 4.0,
}  # fmt: skip


# How much of a sound that goes on for minutes may lie between 2 and 10 kHz, dB of the whole. Microphones hear the air
# around a motor and a wheel as well, and that hiss is what stays in the ear when everything else changes.
HISS = {"roll": -13.0, "skid": -9.0, "track": -14.0, "boost": -20.0, "scrape": -7.0, "engine": -16.0}


@dataclass
class Cut:
    """A finished sound and what is worth knowing about it."""

    wave: np.ndarray
    # Problems by weight: 0 is flawless, above 10 is unusable.
    faults: float = 0.0
    notes: list = field(default_factory=list)
    hz: float | None = None
    # Motors that climb: the note at some moments, [(second, Hz), ...].
    curve: list | None = None

    def blame(self, weight, note):
        self.faults += weight
        self.notes.append(note)


def options_of(sound, take):
    """The options of a sound, for one of its takes."""
    punch = {} if take in sound.cut.get("plain", ()) else sound.cut.get("punch", {})
    return {**sound.cut, **punch}


def cut(sound, raw, event=0, speed=1.0, stretch=None, take=None):
    """`raw` is [2, samples] at 48 kHz. `event` picks a later event of the same take. `speed` plays it faster, for
    more variations. `stretch` uses only these seconds of it, (from, to). `take` is its generation id."""
    options = options_of(sound, take)
    stereo = sound.kind in STEREO
    x = raw if stereo else dsp.to_mono(raw)
    if "clean" in options:
        x = dsp.cleaned(x, options["clean"])
    if stretch:
        x = x[..., int(stretch[0] * RATE) : int(stretch[1] * RATE)]
    x = dsp.resampled(x, options.get("speed", 1.0) * speed)
    if "spin" in options:
        x = _spun(x, options["spin"])
    if "bars" in options:
        result = _tune(sound, x, options)
    elif sound.kind in ENDLESS:
        result = _loop(sound, x, options)
    else:
        result = _burst(sound, x, options, event)
    if forge.wanted(options) and "add" not in options and result.wave.shape[-1] > 0.012 * RATE:
        result.wave = forge.forged(result.wave, options, wrap=sound.kind in ENDLESS)
    result.wave = slim(sound, result.wave)
    most = HISS.get(sound.name.split("/")[0])
    # A clockwork motor, papers and what is wet are nothing but hiss.
    if sound.kind in ENDLESS and most is not None and not any(word in sound.name for word in ("thimble", "paper", "fabric", "wind")):
        result.wave = without_hiss(result.wave, most, wrap=True)
    level(sound, result)
    return result


def hiss(wave):
    power = np.abs(np.fft.rfft(wave)) ** 2
    freq = np.fft.rfftfreq(len(wave), 1 / RATE)
    return float(10 * np.log10(power[(freq > 2000) & (freq < 10_000)].sum() / max(power.sum(), 1e-12) + 1e-9))


def without_hiss(wave, most, wrap=False, deepest=12):
    """Turns down what lies above 2 kHz, as far as it must to be less than `most`, and not further than `deepest` dB."""
    result = wave
    for less in range(1, deepest + 1):
        if hiss(result) <= most:
            break
        result = dsp.filtered(wave, dsp.shelf(1800, -less, high=True), wrap)
    return result


def body(wave):
    """Energy of the whole wave against that of its loudest eighth of a second, dB."""
    power, size = wave**2, RATE // 8
    return float(10 * np.log10(max(power.sum(), 1e-12) / max(dsp.moving_mean(power, size).max() * size, 1e-12)))


def slim(sound, wave):
    """Lets a one-shot die away as fast as it must to stay under its `BODY`."""
    most = BODIES.get(sound.name, BODY.get(sound.group))
    if sound.kind in ENDLESS or wave.ndim != 1 or most is None or body(wave) <= most:
        return wave
    slow, fast = 4.0, 160.0
    for _ in range(9):
        rate = (slow * fast) ** 0.5
        slow, fast = (rate, fast) if body(wave * _falling(wave, 0.08, rate)) > most else (slow, rate)
    wave = wave * _falling(wave, 0.08, fast)
    wave, _ = _trim_tail(wave, wave, {}, TAIL.get(sound.group, 46.0))
    return dsp.centred(dsp.fade_out(wave, min(0.35 * len(wave) / RATE, 0.12)))


def _color(x, options, wrap):
    sections = dsp.highpass(max(RUMBLE_HZ, options.get("low", 0)))
    if options.get("low", 0) > 60:
        sections = sections + dsp.highpass(options["low"])
    if "high" in options:
        sections = sections + dsp.lowpass(options["high"])
    for hz, decibels in options.get("tilt", ()):
        sections = sections + dsp.shelf(hz, decibels, high=hz >= 700)
    return dsp.filtered(x, sections, wrap)


def _spun(x, points):
    """The whir of a steady motor, played as a motor that gets going or runs down: slower is lower and quieter.
    `points` are (seconds, speed)."""
    seconds, speed = np.array(points, dtype=float).T
    time = np.arange(int(seconds[-1] * RATE)) / RATE
    speed = dsp.moving_mean(np.interp(time, seconds, speed), 0.08 * RATE)
    begin = 0.3 * RATE
    room = (len(x) - 2 * begin) / speed.sum()
    if room < 1:
        speed = speed * room
    return dsp.sinc_read(x, begin + np.cumsum(speed)) * np.minimum(speed, 1.0) ** 1.3


# ---- one-shots ----


def events(x, below=38.0, join=0.09):
    """Separate things heard in a take: (start, end, peak dB), loudest first."""
    env = dsp.envelope(x, 0.005)
    top, floor = env.max(), np.percentile(env, 10)
    heard = env > max(top - below, min(floor + 9, top - 12))
    edges = np.flatnonzero(np.diff(np.concatenate([[0], heard.astype(int), [0]])))
    spans = [list(pair) for pair in edges.reshape(-1, 2)]
    merged = []
    for start, end in spans:
        if merged and start - merged[-1][1] < join * RATE:
            merged[-1][1] = end
        else:
            merged.append([start, end])
    found = [(s, e, float(env[s:e].max())) for s, e in merged]
    return sorted(found, key=lambda f: -f[2])


def strikes(x, rise=9.0, least=0.03, join=0.0):
    """The single strikes of a take that rattles or bounces: (start, end, peak dB), loudest first. One ends where the
    next begins; those that begin less than `join` seconds after another one belong to it."""
    hop = int(0.001 * RATE)
    env = np.concatenate([[-200.0], dsp.envelope(x, 0.003)[::hop]])
    top = env.max()
    # `peak` is the top of the strike that is going on, None once it has begun to fade.
    feet, rises, peaks, foot, low, peak = [], [], [], 0, env[0], None
    for i, value in enumerate(env):
        if peak is not None:
            peaks[-1] = peak = max(peak, float(value))
            if value > peak - 4:
                continue
            peak, low, foot = None, value, i
        if value < low:
            low, foot = value, i
        elif value > low + rise and value > top - 16:
            feet.append(foot)
            rises.append(i * hop)
            peaks.append(float(value))
            peak = float(value)
    feet = [max(0, f - 1) for f in feet]
    ends = [f * hop - hop for f in feet[1:]] + [len(x)]
    found, risen = [], -RATE
    for start, rise_at, end, level in zip([f * hop for f in feet], rises, ends, peaks):
        if found and start - risen < join * RATE:
            found[-1] = (found[-1][0], end, max(level, found[-1][2]))
        else:
            found.append((start, end, level))
            risen = rise_at
    return sorted((f for f in found if f[1] - f[0] > least * RATE), key=lambda f: -f[2])


def _burst(sound, x, options, event):
    x = _color(x, options, wrap=False)
    mix = x if x.ndim == 1 else x.mean(axis=0)
    single = options.get("single", False)
    join = options.get("join", JOIN.get(sound.name.split("_")[0], 0.0))
    found = strikes(mix, join=join) if single else [f for f in events(mix) if f[2] > events(mix)[0][2] - 14]
    result = Cut(x)
    if event >= len(found):
        result.blame(99, "no such event")
        return result
    if sound.kind == HIT:
        begin, close, _ = sorted(found, key=lambda f: -f[2])[event]
        near = mix[begin:close]
        start = begin + _onset(near, options.get("below", 26.0), options.get("reach", 0.25))
        stop = close
        later = [f for f in found if f[0] >= close]
        stop = close if single else min([stop + int(0.35 * RATE)] + [f[0] for f in later] + [len(mix)])
    else:
        heard = events(mix, below=options.get("below", 50.0 if sound.kind == RISE else 42.0))
        start, stop = min(f[0] for f in heard), max(f[1] for f in heard)
        stop = min(len(mix), stop + int(0.12 * RATE))
        if sound.kind == WHOLE:
            start = _first_strike(mix, start, stop, options.get("lead", 12.0))
    lead = {HIT: 0.001, RISE: 0.02}.get(sound.kind, 0.003)
    start = max(0, start - int(lead * RATE))
    piece = x[..., start:stop]
    part = mix[start:stop]
    if "fall" in options:
        falling = _falling(part, *options["fall"])
        piece, part = piece * falling, part * falling
    piece, part = _trim_tail(piece, part, options, TAIL.get(sound.group, 56.0))
    if len(part) < 0.012 * RATE:
        result.blame(99, "nothing there")
        return result
    length = piece.shape[-1] / RATE
    piece = dsp.fade_in(piece, {HIT: 0.0008, RISE: 0.02}.get(sound.kind, 0.002))
    default = min(0.35 * length, 0.25)
    piece = dsp.fade_out(piece, min(options.get("fade", default), length * 0.8))
    result.wave = dsp.centred(piece)
    _judge_burst(sound, result, mix, part, start, stop, single, options.get("several", False))
    return result


def _first_strike(x, start, stop, lead):
    """What starts a sound in the game must be heard at once, not after a second of rustling."""
    env = dsp.envelope(x, 0.004)
    strong = start + int(np.flatnonzero(env[start:stop] > env[start:stop].max() - lead)[0])
    low = max(start, strong - int(0.05 * RATE))
    before = env[low : strong + 1]
    quiet = np.flatnonzero(before < env[strong] - 16)
    return low + int(quiet[-1] if len(quiet) else np.argmin(before))


def _onset(x, below, reach):
    env = dsp.envelope(x, 0.001)
    peak = int(np.argmax(dsp.envelope(x, 0.003)))
    low = max(0, peak - int(reach * RATE))
    quiet = np.flatnonzero(env[low : peak + 1] < env[peak] - below)
    return low + int(quiet[-1]) if len(quiet) else low


def _falling(x, hold, rate):
    """The gain that keeps a sound under a line falling by `rate` dB per second, `hold` seconds after it got loud. What
    is below the line stays as it is, and so does the rattle inside: only the slow course of the level is followed."""
    env = dsp.envelope(x, 0.08)
    loud = np.flatnonzero(env > env.max() - 3)[0]
    line = env.max() - rate * np.maximum((np.arange(len(x)) - loud) / RATE - hold, 0)
    return dsp.gain(dsp.moving_mean(np.minimum(line - env, 0), 0.05 * RATE))


def dying(sound, wave):
    """A one-shot laid together out of several, held under the falling line of its `fall`: what lies over a blast must
    not go on when the blast itself is over."""
    wave = wave * _falling(wave, *sound.cut["fall"])
    wave, _ = _trim_tail(wave, wave, sound.cut, TAIL.get(sound.group, 56.0))
    return dsp.centred(dsp.fade_out(wave, min(0.35 * len(wave) / RATE, 0.25)))


def _trim_tail(piece, part, options, depth):
    env = dsp.envelope(part, 0.02)
    peak = env.max()
    floor = np.percentile(env, 5)
    heard = np.flatnonzero(env > max(peak - depth, min(floor + 4, peak - 30)))
    end = min(len(part), (int(heard[-1]) if len(heard) else len(part)) + int(0.02 * RATE))
    if "longest" in options:
        end = min(end, int(options["longest"] * RATE))
    return piece[..., :end], part[:end]


def _judge_burst(sound, result, whole, part, start, stop, single, several):
    env = dsp.envelope(part, 0.003)
    peak = env.max()
    outside = whole if single else np.concatenate([whole[: max(0, start - 480)], whole[stop + 480 :]])
    if len(outside) > 0.05 * RATE:
        floor = float(np.percentile(dsp.envelope(outside, 0.02), 10 if single else 50)) - peak
        if floor > -48:
            result.blame((floor + 48) / 6, f"noise {floor:.0f}")
    if np.mean(np.abs(whole) > 0.997) > 2e-4:
        result.blame(2, "clipped")
    if peak < -38:
        result.blame((-38 - peak) / 6, f"faint {peak:.0f}")
    if sound.kind == HIT:
        reached = np.flatnonzero(env > peak - 6)[0] / RATE
        if reached > 0.03:
            result.blame(min(4, (reached - 0.03) * 20), f"slow {reached * 1000:.0f}ms")
        if sound.want > 1 and _strikes(part) > 1 and not single and not several:
            result.blame(2.5, f"{_strikes(part)} strikes")
    if stop >= len(whole) - 10 and env[-int(0.02 * RATE) :].max() > peak - 30:
        result.blame(2, "cut off by the take")


def _strikes(part):
    """How often the level jumps up again after having fallen: a bounce or a double hit."""
    env = dsp.envelope(part, 0.012)[:: int(0.004 * RATE)]
    top = env.max()
    strikes, low = 1, None
    for value in env:
        if low is None:
            low = value if value > top - 6 else None
            continue
        low = min(low, value)
        if value > low + 8 and value > top - 14:
            strikes += 1
            low = value
    return strikes


# ---- loops ----


def _loop(sound, x, options):
    result = Cut(x)
    if "whir" in options:
        import clockwork

        wave = clockwork.running(x, strikes, options["note"], *options["whir"])
        result.hz = options["note"]
        result.wave = wave[0]
        return result
    x = np.atleast_2d(x)
    if "until" in options:
        x = x[:, : int(options["until"] * RATE)]
    for begin, end in sorted(options.get("without", ()), reverse=True):
        x = _left_out(x, begin, end)
    # The generator fades some takes in and out: use only what has the full level. Motors look for themselves.
    if "note" not in options:
        x = _steady_part(x)
    if x.shape[-1] < 1.2 * RATE:
        result.blame(99, "no steady part")
        return result
    if "note" in options:
        x = _motor(sound, result, x, options)
        if x is None:
            return result
        if "lope" in options:
            # Every second beat weaker: the motor seems to turn half as fast, and unevenly.
            turn = _beats(x, result.hz)
            x = x * (1 - options["lope"] * np.sin(turn / 4) ** 2)
            result.hz = (turn[-1] - turn[0]) / (4 * np.pi) * RATE / len(turn)
        if x.shape[-1] < MOTOR_SECONDS * RATE:
            x = _longer(_evened(x, options.get("flat", 0.85)), MOTOR_SECONDS * 1.4)
    if options.get("texture"):
        sources = [x] + [_same_kind(take, options) for take in options.get("also", ())]
        sources = [_color(source, options, wrap=False) for source in sources]
        wave = _texture(sources, options.get("length", 5.5), options.get("thick", 1))
        if wave is None:
            result.blame(99, "no full parts")
            return result
        over = options.get("calm", CALM.get(sound.name.split("/")[0]))
        if over is not None:
            wave = _calmed(wave, over)
        result.wave = wave[0]
        _judge_loop(result, wave[0], (0, 1), sound)
        return result
    x = _evened(x, options.get("flat", 0.85))
    x = _color(x, options, wrap=False)
    default = {ENGINE: 5.0, PLACE: 24.0}.get(sound.kind, 5.5)
    wave, match = _closed(x, options.get("length", default), options.get("blend"), result.hz)
    wave = _evened(wave, 0.5, wrap=True)
    over = options.get("calm", CALM.get(sound.name.split("/")[0]))
    if over is not None:
        wave = _calmed(wave, over)
    _judge_loop(result, wave.mean(axis=0), match, sound)
    result.wave = wave if sound.kind in STEREO else wave[0]
    return result


def _motor(sound, result, x, options):
    """The stretch of a take where its note holds, brought to the wanted note."""
    if "held" in options:
        import motors

        result.hz = options["note"]
        return motors.held(x[0], options["note"], *options["held"])
    # `own`: the note the take has. `track`: where to follow it, when it whines at a multiple of a deeper note.
    own = options.get("own")
    track = options.get("track", own)
    found = pitch.steadied(x, track or options["note"], 0.12 if own else options.get("wide", 0.5))
    if found is None:
        result.blame(99, "no steady note")
        return None
    x, hz, run = found
    if own:
        hz *= own / track
    slowest, fastest = (0.5, 2.1) if own else (0.75, 1.33)
    factor = float(np.clip(options["note"] / hz, slowest, fastest))
    slow = x
    x, result.hz = dsp.resampled(x, factor), hz * factor
    if own:
        x = _same_body(slow, x, options.get("body", 0.6))
    for take, their, level in options.get("with", ()):
        x = _joined(x, take, their, options["note"], level)
    seconds = x.shape[-1] / RATE
    if seconds < 3.2:
        result.blame((3.2 - seconds) * 1.2, f"only {seconds:.1f}s")
    result.blame(run.wobble * 50, f"wobble {run.wobble * 100:.1f}%")
    result.blame(max(0.0, 7 - run.clear) * 0.4, f"clear {run.clear:.1f}")
    result.blame(abs(np.log2(factor)) * 2, f"x{factor:.2f}")
    # The mixer pitches by this note, so the loudest low partials should be it or its octave, not half of it.
    half, note, both, octave = partials(x[0], result.hz)
    result.blame(max(0.0, half + 4 - max(note, octave)) * 0.3, f"half {half - max(note, octave):+.0f}dB")
    result.blame(max(0.0, both + 2 - max(note, octave)) * 0.15, "")
    result.notes.pop()
    missed = abs(np.log2(result.hz / options["note"]))
    if missed > 0.03:
        result.blame(missed * 12, f"{result.hz:.0f} Hz")
    return x


def _beats(x, hz):
    """Where a motor is between two of its beats, 2 pi for each of them, followed through its loudness curve."""
    power = np.mean(x**2, axis=0)
    spectrum = np.fft.fft(power - power.mean())
    around = np.fft.fftfreq(len(power), 1 / RATE)
    spectrum[np.abs(around / hz - 1) > 0.05] = 0
    return np.unwrap(np.angle(np.fft.ifft(spectrum)))


def _joined(x, take, own, note, level):
    """Lays a second take of the same motor, brought to the same note, under the first one. `level` in dB against it."""
    other, hz, _ = pitch.steadied(np.atleast_2d(dsp.to_mono(Shelf().wave(take))), own, 0.12)
    fast = _same_body(other, dsp.resampled(other, note / hz), 0.6)
    n = min(x.shape[-1], fast.shape[-1])
    x, fast = x[:, :n], fast[:, :n]
    return x + fast * dsp.gain(level) * np.sqrt(np.mean(x**2) / np.mean(fast**2))


def _same_body(before, after, share):
    """A motor at twice the speed still has the same exhaust: puts most of the colour of a take back after its speed
    was changed, so that it sounds faster and not smaller."""
    middle = 50 * 2 ** ((np.arange(24) + 0.5) * 8.5 / 24)
    change = np.mean([_shape(a) - _shape(b) for a, b in zip(before, after)], axis=0)
    change = np.clip(share * (change - np.median(change)), -10, 10)
    freq = np.fft.rfftfreq(after.shape[-1], 1 / RATE)
    curve = np.interp(np.log2(np.maximum(freq, 1)), np.log2(middle), change)
    return np.fft.irfft(np.fft.rfft(after) * 10 ** (curve / 20), after.shape[-1])


def partials(x, hz):
    """Levels in dB at 0.5, 1, 1.5 and 2 times a note."""
    power = np.abs(np.fft.rfft(x * np.hanning(len(x)))) ** 2
    freq = np.fft.rfftfreq(len(x), 1 / RATE)
    near = lambda f: 10 * np.log10(power[np.abs(freq - f) < max(0.03 * f, 1.0)].sum() + 1e-12)
    return [near(hz * k) for k in (0.5, 1.0, 1.5, 2.0)]


def _steady_part(x):
    env = dsp.envelope(x.mean(axis=0) if x.shape[0] == 1 else np.sqrt(np.mean(x**2, axis=0)), 0.12)
    usual = np.median(env)
    good = env > usual - 5
    first, last = np.flatnonzero(good)[[0, -1]]
    margin = int(0.06 * RATE)
    first = first + margin if first > 0 else 0
    last = last - margin if last < len(env) - 1 else len(env)
    return x[:, first:last]


def _evened(x, amount, wrap=False):
    """Takes slow swells out of a loop, so that it does not breathe every time around."""
    width = 0.7 * RATE
    power = np.mean(x**2, axis=0)
    if wrap:
        pad = min(len(power), int(width))
        smooth = dsp.moving_mean(np.concatenate([power[-pad:], power, power[:pad]]), width)[pad:-pad]
    else:
        smooth = dsp.moving_mean(power, width)
    smooth = np.maximum(smooth, 1e-10)
    correction = (np.exp(np.mean(np.log(smooth))) / smooth) ** (amount / 2)
    return x * np.clip(correction, 0.4, 2.5)


def _calmed(wave, over):
    """A rare loud tick in a loop comes around every few seconds, and the ear learns it. Every band is held to `over` dB
    above the level that it passes only a twentieth of the time, so knocks and crackles that belong there stay."""
    edges = (0, 400, 1600, 5000, RATE)
    size = wave.shape[-1]
    octave = np.log2(np.maximum(np.fft.rfftfreq(size, 1 / RATE), 1.0))
    spectrum = np.fft.rfft(wave)
    # Share of every frequency that lies above an edge: soft over half an octave, so the bands add up to the whole.
    above = [np.clip((octave - np.log2(max(e, 1))) * 2 + 0.5, 0, 1) for e in edges]
    above[0][:], above[-1][:] = 1.0, 0.0
    near = int(0.004 * RATE)
    round_trip = lambda y: np.concatenate([y[-4 * near :], y, y[: 4 * near]])
    calm = np.zeros_like(wave)
    for low, high in zip(above, above[1:]):
        band = np.fft.irfft(spectrum * (low - high), size)
        level = dsp.moving_mean(round_trip(np.mean(band**2, axis=0)), 2 * near)
        most = np.percentile(level, 95) * 10 ** (over / 10)
        gain = np.sqrt(np.minimum(1.0, most / np.maximum(level, 1e-14)))
        # Ready a moment before the tick, back a moment after it.
        gain = -np.max(np.lib.stride_tricks.sliding_window_view(np.pad(-gain, near, mode="edge"), 2 * near + 1), axis=-1)
        calm += band * dsp.moving_mean(gain, 2 * near)[4 * near : -4 * near]
    return calm


def _texture(sources, seconds, layers=1, grain=0.9, blend=0.3):
    """An endless texture without gaps: pieces from the full parts of some takes, laid around a circle with soft edges."""
    size, soft = int(grain * RATE), int(blend * RATE)
    spots = [(x, start) for x in sources for start in _full_parts(x, size)]
    if len(spots) < 8:
        return None
    random = np.random.default_rng(64)
    hop = size - soft
    count = max(3, round(seconds * RATE / hop))
    loop = np.zeros((sources[0].shape[0], count * hop))
    ramp = np.sin((np.arange(soft) + 0.5) / soft * np.pi / 2)
    window = np.concatenate([ramp, np.ones(size - 2 * soft), ramp[::-1]])
    for layer in range(layers):
        # Pieces from all over the takes, neighbours from different places.
        order = random.permutation(count)
        for i in range(count):
            x, start = spots[int((order[i] + random.uniform(0.2, 0.8)) / count * len(spots))]
            piece = x[:, start : start + size]
            piece = piece / np.sqrt(np.mean(piece**2) + 1e-12) * window
            at = (np.arange(size) + i * hop + layer * hop // layers) % loop.shape[-1]
            loop[:, at] += piece
    return loop * 0.1


def _full_parts(x, size):
    """Where stretches of `size` samples begin that have no gap in them."""
    step = RATE // 100
    env = dsp.envelope(np.sqrt(np.mean(x**2, axis=0)), 0.05)[::step]
    full = np.concatenate([[0], np.cumsum(env > np.percentile(env, 70) - 7)])
    width = size // step
    share = (full[width:] - full[:-width]) / width
    return [int(i) * step for i in np.flatnonzero(share > 0.94) if i * step + size <= x.shape[-1]]


def _same_kind(take, options):
    """Another take of a loop, prepared like its first one."""
    x = dsp.resampled(dsp.to_mono(Shelf().wave(take)), options.get("speed", 1.0))
    return _steady_part(np.atleast_2d(x))


def _left_out(x, begin, end, soft=0.5):
    """A take without the seconds from `begin` to `end`, blended over."""
    a, b, n = int(begin * RATE), int(end * RATE), int(soft * RATE)
    angle = (np.arange(n) + 0.5) / n * np.pi / 2
    middle = x[:, a - n : a] * np.cos(angle) + x[:, b : b + n] * np.sin(angle)
    return np.concatenate([x[:, : a - n], middle, x[:, b + n :]], axis=1)


def _longer(x, seconds, grain=0.55, blend=0.09, slide=0.09):
    """More of a motor that holds its note only for a moment: pieces from all over the stretch, each slid until its wave
    lies on the end of the one before, so that neither the note nor the lope of the cylinders misses a beat."""
    size, soft, slide = int(grain * RATE), int(blend * RATE), int(slide * RATE)
    last = x.shape[-1] - size - slide
    if last < 0.2 * RATE:
        return x
    mix = x.mean(axis=0)
    random = np.random.default_rng(64)
    ramp = (np.arange(soft) + 0.5) / soft * np.pi / 2
    out, before = [x[:, :size]], [0]
    while sum(part.shape[-1] for part in out) < seconds * RATE:
        end = out[-1][:, -soft:]
        tail = end.mean(axis=0)
        color = _shape(out[-1].mean(axis=0)[-size // 2 :])
        best = None
        for low in random.integers(0, last + 1, 14):
            # Not where the last two pieces came from: that would be the same second again.
            if min(abs(low - b) for b in before[-2:]) < 0.12 * last:
                continue
            area = mix[low : low + slide + soft]
            total = np.cumsum(np.concatenate([[0.0], area**2]))
            norm = np.sqrt(np.maximum((total[soft:] - total[:-soft]) * np.sum(tail**2), 1e-12))
            score = np.correlate(area, tail, "valid") / norm
            at = int(np.argmax(score))
            fit = float(score[at]) - 0.04 * np.mean(np.abs(_shape(mix[low + at : low + at + size // 2]) - color))
            if best is None or fit > best[0]:
                best = (fit, low + at, float(np.clip(score[at], 0, 1)))
        if best is None:
            continue
        _, start, alike = best
        rise, fall = np.sin(ramp), np.cos(ramp)
        fix = 1 / np.sqrt(1 + 2 * rise * fall * alike)
        piece = x[:, start : start + size].copy()
        out[-1] = out[-1][:, :-soft]
        piece[:, :soft] = (piece[:, :soft] * rise + end * fall) * fix
        out.append(piece)
        before.append(start)
    return np.concatenate(out, axis=1)


def _shape(x, count=24):
    """Spectrum of a short piece in `count` bands, dB."""
    power = np.abs(np.fft.rfft(x * np.hanning(len(x)))) ** 2
    freq = np.fft.rfftfreq(len(x), 1 / RATE)
    edges = np.searchsorted(freq, 50 * 2 ** (np.arange(count + 1) * 8.5 / count))
    total = np.cumsum(np.concatenate([[0.0], power]))
    return 10 * np.log10(np.maximum((total[edges[1:]] - total[edges[:-1]]) / len(x), 1e-12))


def _closed(x, length, blend, hz):
    """Makes the end run into the start: finds two places that sound alike and blends one into the other."""
    n = x.shape[-1]
    mix = x.mean(axis=0)
    blend = int((blend or (0.12 if hz else 0.5)) * RATE)
    blend = min(blend, n // 5)
    want = min(int(length * RATE), n - blend - 1)
    shortest = max(int(want * 0.6), int(0.8 * RATE))
    step = int(0.05 * RATE)
    size = max(blend, int(0.25 * RATE))
    starts = np.arange(0, max(1, n - size), step)
    shapes = np.array([_shape(mix[s : s + size]) for s in starts if s + size <= n])
    best = None
    for i in range(len(shapes)):
        for j in range(i + 1, len(shapes)):
            span = starts[j] - starts[i]
            if span < shortest or span > want * 1.15 or starts[j] + blend > n:
                continue
            distance = np.mean(np.abs(shapes[i] - shapes[j])) + 2.0 * max(0, 1 - span / want)
            if best is None or distance < best[0]:
                best = (distance, starts[i], span)
    if best is None:
        best = (9.0, 0, n - blend - 1)
    distance, start, span = best
    head = mix[start : start + blend]
    # Slide the end until its wave lies on the wave of the start. For motors this lands on a whole number of
    # turns, for noise it changes nothing.
    slide = int(min(0.03 * RATE if not hz else max(1.2 * RATE / hz, 0.03 * RATE), 0.2 * RATE))
    low = max(start + shortest, start + span - slide)
    high = min(n - blend, start + span + slide)
    area = mix[low : high + blend]
    if high > low + 1:
        size = dsp._fast_size(len(area) + blend)
        cross = np.fft.irfft(np.fft.rfft(area, size) * np.conj(np.fft.rfft(head, size)), size)[: high - low]
        power = dsp.moving_mean(area**2, 1)
        total = np.cumsum(np.concatenate([[0.0], power]))
        norm = np.sqrt(np.maximum((total[blend : blend + high - low] - total[: high - low]) * np.sum(head**2), 1e-12))
        score = cross / norm
        offset = int(np.argmax(score))
        end, alike = low + offset, float(score[offset])
    else:
        end, alike = start + span, 0.0
    body = x[:, start:end].copy()
    ramp = (np.arange(blend) + 0.5) / blend
    rise, fall = np.sin(ramp * np.pi / 2), np.cos(ramp * np.pi / 2)
    alike = np.clip(alike, 0, 1)
    # Two alike waves add up, two unlike ones do not: keep the power the same in both cases.
    fix = 1 / np.sqrt(1 + 2 * rise * fall * alike)
    # What followed the end now fades out over the start, so the step from last to first sample is a real one.
    body[:, :blend] = (body[:, :blend] * rise + x[:, end : end + blend] * fall) * fix
    return body, (distance, alike)


def seam_facts(wave):
    """How the step around the end compares with the inside: level change in dB and how unusual the change of
    colour is (0.5 = like any other place, 1 = the oddest place of the loop)."""
    size = int(0.06 * RATE)
    round_ = np.concatenate([wave[-size:], wave[:size]])
    level = dsp.envelope(round_[:size], 10)[size // 2] - dsp.envelope(round_[size:], 10)[size // 2]

    def change(at):
        left = np.take(wave, np.arange(at - size, at), mode="wrap")
        right = np.take(wave, np.arange(at, at + size), mode="wrap")
        return np.mean(np.abs(_shape(left, 16) - _shape(right, 16)))

    inside = np.array([change(at) for at in np.linspace(0, len(wave), 41, endpoint=False)[1:].astype(int)])
    return float(level), float(np.mean(inside < change(0)))


def seam_bend(wave):
    """How sharply the wave bends between its last and first sample, as a share of the sharpest bends inside. Above 1
    it would click."""
    inside = np.percentile(np.abs(np.diff(wave, 2)), 99.9)
    across = max(abs(wave[0] - 2 * wave[-1] + wave[-2]), abs(wave[1] - 2 * wave[0] + wave[-1]))
    return float(across / max(inside, 1e-9))


def _judge_loop(result, wave, match, sound):
    distance, alike = match
    level, odd = seam_facts(wave)
    if abs(level) > 2.5:
        result.blame(abs(level) - 2.5, f"seam {level:+.1f}dB")
    # The rule of crates/sound_files/src/check.rs, a little stricter.
    parts = wave[: len(wave) // 2400 * 2400].reshape(-1, 2400)
    levels = 10 * np.log10(np.maximum(np.mean(parts**2, axis=1), 1e-10))
    step = abs(levels[0] - levels[-1])
    if step > max(np.abs(np.diff(levels)).max(), 3.0) * 0.95:
        result.blame(4, f"jumps {step:.1f}dB")
    if odd > 0.97:
        result.blame(1, "seam stands out")
    if seam_bend(wave) > 1:
        result.blame(3, f"seam bends {seam_bend(wave):.1f}")
    result.notes.append(f"seam {distance:.1f}/{alike:.2f}")
    env = dsp.envelope(wave, 0.1)[:: RATE // 50]
    swing = np.percentile(env, 95) - np.percentile(env, 5)
    if swing > 7:
        result.blame((swing - 7) / 3, f"uneven {swing:.0f}dB")
    if np.mean(np.abs(wave) > 0.997) > 2e-4:
        result.blame(1.5, "clipped")


def _tune(sound, x, options):
    """Music: whole bars of one take, with bars of other takes laid over them in step."""
    result = Cut(x)
    beat = 60 / options["bpm"] * RATE
    wave = _bars(x, options["bars"], 4 * beat)
    if sound.kind != TRACK:
        if wave is None:
            result.blame(99, "the take is too short")
        else:
            result.wave = _color(dsp.fade_out(wave, 0.015), options, wrap=False)
        return result
    for ident, bars, decibels, echoes in options.get("over", []):
        layer = _bars(Shelf().wave(ident), bars, 4 * beat)
        if wave is None or layer is None:
            break
        wave = wave + layer * dsp.gain(decibels)
        for later, quieter in echoes:
            wave = wave + np.roll(layer, round(later * beat), axis=1) * dsp.gain(decibels + quieter)
    if wave is None:
        result.blame(99, "the take is too short")
        return result
    result.wave = _color(wave, options, wrap=True)
    there = music.at_the_seam(result.wave, options["bpm"])
    result.blame(max(0.0, there - 1.3) * 5, f"seam {there:.2f} of a usual bar line")
    return result


def _bars(x, stretches, bar, soft=0.012):
    """Stretches of whole bars one after the other. The last milliseconds before a bar line lead over to the moment
    before the next stretch, so that nothing clicks and every first beat keeps its attack. Stretches that begin where
    the same chord was played before as at their end also carry the right echo over the line. Stretches with a tempo of
    their own are played as much faster or slower as they need to take the usual time."""
    width = int(soft * RATE)
    fall = np.cos((np.arange(width) + 0.5) / width * np.pi / 2)
    early = np.pad(x, ((0, 0), (width, 0)))
    parts, played = [], 0
    for first, count, *tempo in stretches:
        # Rounding happens on the whole loop, not in every stretch: tunes of the same length stay in step.
        size = round((played + count) * bar) - round(played * bar)
        begin, speed = (first * RATE, count * 240 / tempo[0] * RATE / size) if tempo else (round(first * bar), 1)
        if begin + size * speed > x.shape[-1]:
            return None
        if tempo:
            part = np.stack([dsp.sinc_read(side, begin + speed * np.arange(-width, size)) for side in x])
        else:
            part = early[:, begin : begin + width + size]
        parts.append((part[:, width:].copy(), part[:, :width]))
        played += count
    for i, (part, _) in enumerate(parts):
        part[:, -width:] = part[:, -width:] * fall + parts[(i + 1) % len(parts)][1] * fall[::-1]
    return np.concatenate([part for part, _ in parts], axis=1)


# ---- loudness ----


def measured(sound, wave):
    steady = sound.kind in ENDLESS or sound.kind in STEREO
    return dsp.loudness_steady(wave) if steady else dsp.loudness_burst(wave)


def level(sound, result):
    """Brings a piece to the loudness of its group, or as close as its peaks allow."""
    wave = result.wave
    if result.faults >= 99:
        return
    endless = sound.kind in ENDLESS
    target = TARGET[sound.group][1 if endless else 0]
    lift = target - measured(sound, wave)
    squeeze = SQUEEZE.get(sound.group, 2.0)
    lift = min(lift, CEILING + squeeze - dsp.true_peak(wave))
    wave = wave * dsp.gain(lift)
    for _ in range(4):
        over = dsp.true_peak(wave) - CEILING
        if over <= 0.02:
            break
        sample_peak = dsp.db(np.abs(wave).max())
        wave = dsp.limit(wave, min(CEILING, sample_peak - over), wrap=endless)
    # The limiter presses one side of an uneven wave more than the other.
    result.wave = wave if endless or sound.kind in STEREO else dsp.centred(wave)
