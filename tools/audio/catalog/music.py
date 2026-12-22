"""Music, 1999: big beat and breakbeat for the matches, a punk band for the menu and the last minute, and a broken toy box
that counts every match in.

Every way to play has two songs, `music/<mode>_hot` with the whole band and `music/<mode>_calm` with drums and bass, and the
same with `_b`. Both halves come from one take: the game lets them run side by side and changes from one to the other on a
bar line, so they share the tempo and are whole phrases long. The countdown is at 120 beats a minute, so that "three, two,
one" falls on its beats, and ends where the match begins. The drum roll is the build-up of the last minute's own song. The
game also runs without any of these files.

`bars` lists the stretches of a take that make the loop: (first bar, number of bars), counted from the start of the file.
The generator keeps the tempo it is asked for exactly and begins on the first beat (measured with music.beat); captures/
is not in the repository, so the stretches were found with the levels and the likeness of single bars.
"""

from .model import SCORE, STING, TRACK, sound


def _song(name, prompt, take, bpm, hot, calm):
    """The two halves of a song for a match."""
    mode, _, side = name.partition("_")
    side = side and "_" + side
    return [
        sound(f"music/{mode}_hot{side}", TRACK, 1, prompt, takes=[take], bpm=bpm, bars=hot),
        sound(f"music/{mode}_calm{side}", TRACK, 1, prompt, takes=[take], bpm=bpm, bars=calm),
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
    *_song(
        "deathmatch_b",
        "Big beat rock, 138 BPM, E minor, instrumental. A cocky five-note fuzz bass riff that sticks after "
        "one listen, answered by snarling guitar and turntable scratches. Huge crunchy live breakbeat with a "
        "loud snare. The riff plays at full power from the second bar, stops dead for one beat at the end of "
        "every phrase, strips to drums and bass for eight bars, then slams back louder with a second guitar "
        "in harmony. Dirty, dry, punchy, playful.",
        "AIOqWx6hcMQBipvktle2", 138, hot=[(56, 16), (32, 8)], calm=[(40, 8)],
    ),
    *_song(
        "race",
        "High speed breakbeat rock, 145 BPM, E minor, instrumental. Chopped funk breaks at full throttle, "
        "distorted bass galloping in sixteenths, a short soaring guitar hook that repeats and climbs, acid "
        "squelches answering it. Full power from the start, one eight bar drums and bass breakdown, then the "
        "hook returns with everything. Dry, punchy, crunchy, wild and fun.",
        "IgHR4fQYPpWrZkpdAEnB", 145, hot=[(16, 32)], calm=[(48, 16)],
    ),
    *_song(
        "race_b",
        "Drum and bass speed with punk guitars, 145 BPM big beat, E minor, instrumental. Rolling breakbeats, "
        "buzzsaw guitar riff, squealing acid lead that climbs higher and higher, siren stabs, abrupt stops "
        "and savage drops, relentless forward rush, blown-out arcade racing energy.",
        "OCBibu8F3MVHYs6Iojyn", 145, hot=[(48, 24), (16, 16)], calm=[(8, 7), (11, 1)],
    ),
    *_song(
        "teams",
        "Dirty funk metal big beat, 132 BPM, E minor, instrumental. Fuzz bass and wah guitar trade a "
        "strutting riff, overdriven organ stabs, giant live breakbeat, cowbell, scratches. Starts at full "
        "power. The riff stops for a one bar drum fill every eight bars. Eight bars of stripped drums and "
        "bass, then the loudest version of the riff. Greasy, cocky, loud.",
        "l5XnSqQygURh8zK1QxRF", 132, hot=[(28, 16), (52, 8), (8, 8)], calm=[(20, 8), (44, 8)],
    ),
    *_song(
        "teams_b",
        "Filthy funk rock big beat, 132 BPM, E minor, instrumental. A strutting fuzz bass riff, screaming wah"
        " guitar, overdriven organ stabs, huge live breakbeats with cowbell, scratches and hard stops. It "
        "starts with the riff at once, builds to a shouting guitar chorus, a drum solo break, and an insane "
        "finale.",
        "61ajkbjAnfmtK7lLGNbw", 132, hot=[(32, 32)], calm=[(8, 8)],
    ),
    *_song(
        "king",
        "Toy-box big beat, 140 BPM, E minor, instrumental. A broken toy piano plays a cocky five-note riff "
        "twice, then the whole band slams into the same riff: snarling fuzz bass, guitar stabs, turntable "
        "scratches, huge crunchy live breakbeat with a loud dry snare. The toy piano keeps answering the "
        "band. Stops dead for one beat at the end of every phrase, strips to drums and bass for eight bars, "
        "then slams back louder. Dirty, dry, punchy, mischievous.",
        "Wchs9VZuDih4ebB4XqFy", 140, hot=[(40, 32), (8, 16)], calm=[(24, 16)],
    ),
    # Its other stretches have shouts in them, which get in the way of the announcer.
    *_song(
        "king_b",
        "Chaotic arcade combat music: a detuned toy xylophone riff alone for four bars, then it drops into "
        "heavy funky big beat with a snarling fuzz bass that doubles the same riff, exactly 140 bpm, E minor, "
        "instrumental. Stomping crunchy live breakbeats, cowbell, turntable cuts, distorted organ stabs, "
        "quirky yet aggressive, saturated loud mix. After the first drop a stripped section of 40 seconds "
        "with only drums and fuzz bass; then the full drop returns with the xylophone riff hammered on top, "
        "wilder and wilder to the end. Tempo never changes, no fade out, no vocals, never cute.",
        "ORxyhVYv8BeRrkLSQyIo", 140, hot=[(16, 16), (48, 16)], calm=[(32, 8)],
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
        "Garage punk rock instrumental with big beat drums, exactly 165 bpm, E minor, buzzing fuzz guitars "
        "playing one unforgettable riff, stomping overdriven drums, dirty bass, shouting-loud attitude "
        "without any voices, late 90s extreme sports video game energy. Full energy from the first beat, no "
        "fade out, no vocals.",
        takes=["qkJj6fk7Nib4nRiTAdHZ"], bpm=165, bars=[(32, 40), (16, 16)],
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
