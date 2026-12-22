"""Music of a toy band. The three match tunes share tempo and chords, so the game can fade between them at any moment:
132 bpm, bars of D, F sharp minor, G and A in the calm one against D, D, G and A in the others, which fit. Calm and
hot are 64 bars long, the last minute 32. The game also runs without any of these files.

`bars` lists the stretches of a take that make the loop: (first bar, number of bars), counted from the start of the
file. The generator keeps the tempo it is asked for exactly (measured with music.beat) and begins on the first beat.
No loop starts at bar 0, because nothing rings on there from a bar before.
"""

from .model import STING, TRACK, sound

_ROOM = "close dry small-room recording, instrumental."
_CHASE = (
    "Playful chase tune by a tiny toy band, exactly 132 bpm, D minor, over one repeating eight-bar chord loop with the "
    "same steady groove from start to end. First minute: sparse and sneaky, only plucked ukulele bass, soft brushed "
    "snare and a few short toy piano notes. Second minute: the same groove and chords at full energy, driving snare "
    "drum, busy toy piano, stabbing kazoo-like muted brass and hand claps. Last part: breathless finale of the same "
    f"groove with double-time hand claps and rising muted brass. Tempo never changes, no breaks, no fade, {_ROOM}"
)
_CHORDS = "exactly 132 bpm, D major, one repeating four-bar chord loop with one chord per bar: D major, F sharp minor, G major, A major."

SOUNDS = [
    sound(
        "music/menu", TRACK, 1,
        "Cheerful cheeky swing tune by a tiny toy band, exactly 112 bpm, F major, catchy toy piano melody, plucked ukulele "
        "bass, brushed snare, kazoo-like muted brass answers and light hand claps. Steady groove from start to end, no "
        f"intro, no breaks, no fade out, {_ROOM}",
        takes=["CXZkjYvlfSj0dLuSaWbz"], bpm=112, bars=[(4, 32)],
    ),
    sound(
        "music/garage", TRACK, 1,
        "Lazy tinkering groove by a tiny toy band, exactly 92 bpm, B flat major, relaxed plucked ukulele bass, brushed "
        "snare, light woodblock ticks, a few dreamy toy piano chords and a soft muted brass phrase now and then. Quiet "
        f"background music with a steady groove from start to end, no intro, no breaks, no fade out, {_ROOM}",
        takes=["0MRX2oZpN4LrGoNMXyAV"], level=-3, bpm=92, bars=[(4, 28)],
    ),
    # It never came to the louder parts it was asked for: sneaky from start to end, twelve bars of it without bass.
    sound("music/match_calm", TRACK, 1, _CHASE, takes=["xv7hAF9HZWwp5GeY25jt"], level=-4, bpm=132, bars=[(4, 64)]),
    sound(
        "music/match_hot", TRACK, 1,
        f"Frantic playful chase tune by a tiny toy band, {_CHORDS} Full energy from the first beat: driving snare drum, "
        "busy running toy piano, bouncing ukulele bass, stabbing kazoo-like muted brass and loud hand claps on every "
        f"backbeat. Same groove from start to end, no intro, no breaks, no ending, {_ROOM}",
        takes=["JswPSrupYH2puesWtNxL"], bpm=132, bars=[(3, 32), (19, 16), (3, 16)],
    ),
    # The take for this one is all snare, claps and woodblock, without a tune: it plays over the hot one, twice as dense.
    sound(
        "music/last_minute", TRACK, 1,
        f"Breathless race-to-the-finish tune by a tiny toy band, {_CHORDS} Very urgent double-time feel: rapid snare rolls, "
        "fast sixteenth-note hand claps and woodblock ticking, hammering toy piano high notes, galloping ukulele bass and "
        "rising kazoo-like muted brass. Highest energy from the first beat to the last, no intro, no breaks, no ending, "
        f"{_ROOM}",
        takes=["JswPSrupYH2puesWtNxL"], level=1, bpm=132, bars=[(3, 32)],
        over=[("cKRvmbFpXVXgeWA0oWTf", [(0, 24), (28, 8)], 5, [(0.25, -5)])],
    ),
    sound(
        "music/victory", STING, 1,
        "Short triumphant fanfare by a tiny toy band, F major, kazoo-like muted brass, toy piano run, snare roll and hand "
        f"claps, ending on one big bright final chord with a small cymbal. Starts at once, {_ROOM}",
        level=1, longest=4.5, fade=2.0,
    ),
    sound(
        "music/defeat", STING, 1,
        "Short sad comic ending by a tiny toy band, D minor, a falling line of kazoo-like muted brass, two slow toy piano "
        f"notes and one last low plucked bass note. Starts at once and stops clearly, {_ROOM}",
        longest=6.0, fade=0.8,
    ),
    sound(
        "music/draw", STING, 1,
        "Short undecided ending by a tiny toy band, D minor, toy piano and ukulele walk up a few steps and stop on an open "
        f"questioning chord with one light woodblock knock. Starts at once and stops clearly, {_ROOM}",
        longest=3.5, fade=1.5,
    ),
]
