"""Music, 1999: big beat and breakbeat for the matches, a punk band for the menu and the last minute, and a broken toy box
that counts every match in.

Every way to play has two songs, `music/<mode>_hot` with the whole band and `music/<mode>_calm` with drums and bass, and the
same with `_b`. Both halves come from one take, but for one song: the game lets them run side by side and changes from one
to the other on a bar line, so they share the tempo and are whole phrases long. The countdown is at 120 beats a minute, so
that "three, two, one" falls on its beats, and ends where the match begins. The drum roll is the build-up of the last
minute's own song. The game also runs without any of these files.

`bars` lists the stretches of a take that make the loop: (first bar, number of bars), counted from the start of the file.
ElevenLabs keeps the tempo it is asked for exactly and begins on the first beat (measured with music.beat); captures/
is not in the repository, so the stretches were found with the levels and the likeness of single bars. Suno takes the tempo
as a suggestion and drifts a little, so its bar lines were measured: (second, number of bars, tempo there).
"""

from .model import SCORE, STING, TRACK, sound


# What Suno is told in a field of its own: what follows what.
PLAN = (
    " One steady tempo from start to end, varied riffs that stay good on repeat. [Intro: drum break alone, 4 bars] [Groove: only "
    "drums and fat bass, sparse, tense, no lead, 16 bars] [Build: snare roll, rising filter] [Drop: full energy, main riff, all "
    "layers, 16 bars] [Groove: stripped back, only drums and bass, 16 bars] [Drop: even bigger, main riff with variations, all "
    "layers, 16 bars] [Breakdown: filtered bass and percussion] [Final Drop: maximum energy, 16 bars] [End: one huge final hit]"
)
# It also hands a song out in its instruments. These are left when the band rests.
GROOVE = ("drums", "percussion", "bass")


def _song(name, prompt, take, bpm, hot, calm, **bare):
    """The two halves of a song for a match. `bare`: more options for the groove."""
    mode, _, side = name.partition("_")
    side = side and "_" + side
    return [
        sound(f"music/{mode}_hot{side}", TRACK, 1, prompt, takes=[take], bpm=bpm, bars=hot),
        sound(f"music/{mode}_calm{side}", TRACK, 1, prompt, takes=[take], bpm=bpm, bars=calm, **bare),
    ]


SOUNDS = [
    # ---- matches ----
    *_song(
        "deathmatch",
        "Big beat rock, 138 BPM, E minor, instrumental. A cocky five-note fuzz bass riff that sticks after "
        "one listen, answered by snarling guitar and turntable scratches. Huge crunchy live breakbeat with a "
        "loud snare. The riff plays at full power from the second bar, stops dead for one beat at the end of "
        "every phrase, strips to drums and bass for eight bars, then slams back louder with a second guitar "
        "in harmony. Dirty, dry, punchy, playful.",
        "ZnO6AEP9WStwI6pF788B", 138, hot=[(40, 32)], calm=[(32, 8), (24, 8)],
    ),
    # Its own groove is as wild as its band: the bass plays the fuzz riff. Another song in E minor lends one, a touch faster.
    sound(
        "music/deathmatch_hot_b", TRACK, 1,
        "big beat with rock guitars, 138 BPM, E minor, instrumental. Stomping compressed breakbeat, dirty fuzz "
        "bass hook, chopped funk guitar stabs, gritty analog synth answering the bass, sudden stops, hand "
        "claps, late 90s arcade swagger, loud punchy saturated mix, playful menace" + PLAN,
        takes=["f83c55eb-086a-41a1-9cb1-615f393be869"], bpm=140, bars=[(137.696, 12, 140.017), (110.262, 16, 139.972)],
    ),
    sound(
        "music/deathmatch_calm_b", TRACK, 1,
        "Big beat rock, 138 BPM, E minor, instrumental. A cocky five-note fuzz bass riff that sticks after "
        "one listen, answered by snarling guitar and turntable scratches. Huge crunchy live breakbeat with a "
        "loud snare. The riff plays at full power from the second bar, stops dead for one beat at the end of "
        "every phrase, strips to drums and bass for eight bars, then slams back louder with a second guitar "
        "in harmony. Dirty, dry, punchy, playful.",
        takes=["AIOqWx6hcMQBipvktle2"], bpm=140, bars=[(69.565, 8, 138)],
    ),
    # Somebody shouts in four bars of its loud half. Two listeners of four missed it, the track of the voice shows it: four
    # bars from before stand in for them.
    *_song(
        "race",
        "late 90s console racing game soundtrack, high speed breakbeat techno rock, 145 BPM, E minor, "
        "instrumental. Chopped frantic drum breaks, driving overdriven bass guitar riff, distorted synth lead "
        "hook, rising filter sweeps, rock guitar stabs, constant forward motion, loud punchy crunchy mix, "
        "adrenaline" + PLAN,
        "626e3d61-0898-4d35-a877-2e4fa45c947c", 148.16,
        hot=[(137.458, 12, 148.034), (143.946, 4, 148.034), (163.393, 12, 148.293)], calm=[(32.911, 8, 146.263)], band=GROOVE,
    ),
    *_song(
        "race_b",
        "High speed breakbeat rock, 145 BPM, E minor, instrumental. Chopped funk breaks at full throttle, "
        "distorted bass galloping in sixteenths, a short soaring guitar hook that repeats and climbs, acid "
        "squelches answering it. Full power from the start, one eight bar drums and bass breakdown, then the "
        "hook returns with everything. Dry, punchy, crunchy, wild and fun.",
        "IgHR4fQYPpWrZkpdAEnB", 145, hot=[(16, 32)], calm=[(48, 16)],
    ),
    # A voice sings in two bars of its loud half and would get in the way of the announcer: the two before them stand in.
    *_song(
        "teams",
        "funky breakbeat rock, 132 BPM, G minor, instrumental. Fat fuzz bass, clavinet and organ stabs, "
        "marching snare breaks, call and response between guitar and synth, gang fight energy, loud punchy "
        "crunchy mix, late 90s attitude" + PLAN,
        "20ded8ee-effa-4b5b-afc1-1b22e98eaab6", 133.23,
        hot=[(143.988, 3, 133.235), (145.79, 2, 133.259), (152.994, 11, 133.219), (129.577, 8, 133.232)],
        calm=[(28.874, 8, 133.64)], band=GROOVE,
    ),
    *_song(
        "teams_b",
        "Dirty funk metal big beat, 132 BPM, E minor, instrumental. Fuzz bass and wah guitar trade a "
        "strutting riff, overdriven organ stabs, giant live breakbeat, cowbell, scratches. Starts at full "
        "power. The riff stops for a one bar drum fill every eight bars. Eight bars of stripped drums and "
        "bass, then the loudest version of the riff. Greasy, cocky, loud.",
        "l5XnSqQygURh8zK1QxRF", 132, hot=[(28, 16), (52, 8), (8, 8)], calm=[(20, 8), (44, 8)],
    ),
    *_song(
        "king",
        "stomping big beat with a fuzz guitar riff, 140 BPM, E minor, instrumental. Heavy swaggering groove, "
        "double-time breakbeats in the drops, brassy synth stabs, growling bass, short toy piano accents, "
        "cocky and heavy, loud saturated punchy mix" + PLAN,
        "13321303-297f-404a-a6a5-a7b14560856d", 144,
        hot=[(80.497, 12, 144.007), (127.164, 12, 144.0), (47.164, 12, 144.0)],
        calm=[(13.817, 6, 143.842), (27.162, 6, 143.986)], band=GROOVE,
    ),
    # Somebody whispers in the last bar of its groove, so another one stands in for it.
    *_song(
        "king_b",
        "Toy-box big beat, 140 BPM, E minor, instrumental. A broken toy piano plays a cocky five-note riff "
        "twice, then the whole band slams into the same riff: snarling fuzz bass, guitar stabs, turntable "
        "scratches, huge crunchy live breakbeat with a loud dry snare. The toy piano keeps answering the "
        "band. Stops dead for one beat at the end of every phrase, strips to drums and bass for eight bars, "
        "then slams back louder. Dirty, dry, punchy, mischievous.",
        "Wchs9VZuDih4ebB4XqFy", 140, hot=[(40, 32), (8, 16)], calm=[(24, 15), (31, 1)],
    ),
    # ---- everything else that goes on ----
    # It begins where the band comes back in: that is the first thing a player hears.
    sound(
        "music/menu", TRACK, 1,
        "Punk big beat, 165 BPM, E minor, instrumental. A cocky six-note guitar riff that sticks after one "
        "listen, answered by fuzz bass and turntable scratches. Live punk drums doubled by a crunchy "
        "breakbeat, loud dry snare. The riff plays at full power from the first second, stops dead for one "
        "beat at the end of every phrase, opens into a soaring octave guitar chorus, strips to drums and bass"
        " for eight bars, then slams back with a second guitar in harmony. Dirty, dry, punchy, playful.",
        takes=["uRnXw0zGhhXvuSwYlEI6"], bpm=165, bars=[(16, 68), (4, 12)],
    ),
    sound(
        "music/menu_b", TRACK, 1,
        "late 90s skate punk rock instrumental, fast distorted power chords, catchy octave guitar hook in the "
        "choruses only, aggressive live drums, punchy picked bass, arcade vehicular combat energy, 165 BPM, E, "
        "tight loud raw production, reckless fun, no vocals. Purely instrumental recording of a live band: two "
        "electric guitars, bass guitar and drums, nobody sings, the hook is played by the guitar. Full-length "
        "track of almost three minutes. One steady tempo from start to end, varied riffs that stay good on "
        "repeat.",
        takes=["56674446-8289-437e-8682-2028be10341e"], bpm=170,
        bars=[(67.871, 24, 170.188), (22.743, 32, 170.183)],
    ),
    # People stand at the workbench for minutes: no scratches that hammer all the time, and room for the clicks.
    sound(
        "music/garage", TRACK, 1,
        "Greasy garage funk, 100 BPM, E minor blues, instrumental. Dusty heavy hip hop break, distorted bass "
        "riff that swaggers, wah guitar talking back, clanging metal percussion like wrenches on steel, dirty"
        " electric piano, turntable cuts. Dark, cool, heavy, head-nodding, never sunny.",
        takes=["aM4aRueaxf6gjdT2dJk6"], bpm=100, bars=[(8, 32)],
    ),
    sound(
        "music/garage_b", TRACK, 1,
        "Greasy garage funk, 100 BPM, E minor blues, instrumental. Dusty heavy hip hop break, distorted bass "
        "riff that swaggers, wah guitar talking back, clanging metal percussion like wrenches on steel, dirty"
        " electric piano, turntable cuts. Dark, cool, heavy, head-nodding, never sunny.",
        takes=["3smdEAlkhF4p2sYg3iwO"], bpm=100, bars=[(10, 32)],
    ),
    # Exactly a minute long.
    sound(
        "music/last_minute", TRACK, 1,
        "Punk metal big beat, 176 BPM, E minor, instrumental. A vicious five-note guitar hook in the very "
        "first second, answered by a siren-like lead guitar and turntable scratches. Double time live drums "
        "with chopped breakbeats, loud dry snare. Every four bars the hook climbs a step higher. Stops dead "
        "for one beat, snare roll, slams back. Strips to drums and fuzz bass for four bars, then the hook "
        "returns twice as thick. Dry, sharp, punchy, thrilling.",
        takes=["eKA9IYLfyA2sEHAWXfvI"], bpm=176, bars=[(48, 16), (0, 16), (80, 12)],
    ),
    # ---- music with an end ----
    # What comes right before the first bar of the last minute in its own take.
    sound(
        "music/drum_roll", STING, 1,
        "Punk metal big beat, 176 BPM, E minor, instrumental. A vicious five-note guitar hook in the very "
        "first second, answered by a siren-like lead guitar and turntable scratches. Double time live drums "
        "with chopped breakbeats, loud dry snare. Every four bars the hook climbs a step higher. Stops dead "
        "for one beat, snare roll, slams back. Strips to drums and fuzz bass for four bars, then the hook "
        "returns twice as thick. Dry, sharp, punchy, thrilling.",
        takes=["eKA9IYLfyA2sEHAWXfvI"], bpm=176, bars=[(46, 2)],
    ),
    # The band drops on the sample after its last one.
    sound(
        "music/countdown", SCORE, 1,
        "Three, two, one: toy xylophone, stomp and fuzz bass, then a snare roll and a galloping guitar, a breath, one "
        "last blow. Written down in countin.py.",
    ),
    sound(
        "music/victory", STING, 1,
        "Triumphant punk rock finish, E major, instrumental: racing snare roll, bright octave guitar melody "
        "of six notes, brass hits, final crashing chord that rings out.",
        takes=["U6mdTgIsV5fHSIP9MG4U"], longest=7.0, fade=1.5,
    ),
    sound(
        "music/defeat", STING, 1,
        "Short defeat ending of a big beat rock song, E minor, instrumental: the fuzz bass riff stumbles, the"
        " drums trip over themselves, the tape slows down and stops, one last low distorted note, a sad wah "
        "guitar.",
        takes=["40WGTyLG36qjajQTVlkw"], longest=6.5, fade=1.2,
    ),
    sound(
        "music/draw", STING, 1,
        "Short undecided ending, E minor, instrumental: two stabbing fuzz guitar chords, a question on the "
        "wah guitar, a drum fill that goes nowhere, one hanging chord with feedback.",
        takes=["n1JBv8emwr6IdzgRGkx3"], longest=5.0, fade=1.2,
    ),
]
