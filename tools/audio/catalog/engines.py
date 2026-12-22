"""Motors: `engine/<slug of the shell>/<idle|low|mid|high|start|stop>`, and what belongs to them.

The four loops are the same motor at four speeds. `hz` in the manifest is the note that rises with the motor speed, so
a mixer can play any speed: pick the two loops around it and play each at `wanted / hz`.
"""

from .model import BLAST, CRASH, ENDLESS_PUNCH, ENGINE, HIT, LOOP, RISE, SNAP, SOFT, TAPE, TICK, WHOLE, sound

# slug: (what it is, idle, low, mid, high, start, stop)
_CLOSE = "constant, close-mic, dry"
_MOTORS = {
    "dustmite": (
        f"Small air-cooled two-cylinder engine idling, uneven rattling putt-putt from a thin exhaust pipe, {_CLOSE}",
        f"Small air-cooled two-cylinder engine held at low revs, rattly popping exhaust, {_CLOSE}",
        f"Small air-cooled two-cylinder engine held at medium revs, buzzing rattling exhaust note, {_CLOSE}",
        f"Small air-cooled two-cylinder engine held at high revs, angry tinny buzzing exhaust, {_CLOSE}",
        "Small air-cooled engine starting, short starter whir, coughs twice and catches, close-mic, dry",
        "Small air-cooled engine shutting off, last uneven pops and a metal tick, close-mic, dry",
    ),
    "zipline": (
        f"Small brushless electric motor turning slowly, quiet steady whine with tiny gear ticks, {_CLOSE}",
        f"Radio-controlled car electric motor at low steady speed, whine with plastic gear mesh, {_CLOSE}",
        f"Radio-controlled car electric motor at medium steady speed, loud whine and buzzing plastic gears, {_CLOSE}",
        f"Radio-controlled car electric motor at full steady speed, screaming high whine and gear noise, {_CLOSE}",
        "Small electric motor powering up, two short beeps and a rising whine, close-mic, dry",
        "Small electric motor cutting out, whine falling quickly to silence, close-mic, dry",
    ),
    "brickhouse": (
        f"Big old V8 muscle car engine idling slowly, deep lumpy burble from open exhaust pipes, {_CLOSE}",
        f"Big V8 muscle car engine held at low revs, deep throaty exhaust rumble, {_CLOSE}",
        f"Big V8 muscle car engine held at medium revs, loud muscular exhaust growl, {_CLOSE}",
        f"Big V8 muscle car engine held at high revs, full roaring exhaust, {_CLOSE}",
        "Big V8 engine starting, heavy starter cranking, roars to life and drops to a lumpy idle, close-mic, dry",
        "Big V8 engine shutting off, rumble stumbles and stops, close-mic, dry",
    ),
    "nightshift": (
        f"Tuned straight-six engine idling, smooth low purr with a raspy exhaust, {_CLOSE}",
        f"Tuned straight-six engine held at low revs, smooth raspy exhaust hum, {_CLOSE}",
        f"Tuned straight-six turbo engine held at medium revs, smooth metallic exhaust howl, {_CLOSE}",
        f"Tuned straight-six turbo engine held at very high revs, screaming metallic howl, {_CLOSE}",
        "Tuned sports car engine starting, quick starter whir, sharp raspy bark and a smooth idle, close-mic, dry",
        "Tuned sports car engine shutting off, smooth hum cuts out, close-mic, dry",
    ),
    "big_gulch": (
        f"Supercharged monster truck V8 idling, violent choppy lope with blower whine, {_CLOSE}",
        f"Supercharged monster truck V8 held at low revs, brutal chopping exhaust and blower whine, {_CLOSE}",
        f"Supercharged monster truck V8 held at medium revs, roaring open exhaust and blower whine, {_CLOSE}",
        f"Supercharged monster truck V8 held at high revs, deafening roar and screaming blower, {_CLOSE}",
        "Monster truck V8 starting, heavy cranking, violent bark and a choppy loping idle, close-mic, dry",
        "Monster truck V8 shutting off, choppy idle dies, blower whine falls away, close-mic, dry",
    ),
    "ridgeback": (
        f"Old four-cylinder off-road diesel engine idling, knocking clatter, {_CLOSE}",
        f"Four-cylinder off-road diesel engine held at low revs, gruff knocking growl, {_CLOSE}",
        f"Four-cylinder off-road turbo diesel engine held at medium revs, gruff rattling drone, {_CLOSE}",
        f"Four-cylinder off-road turbo diesel engine held at high revs, hard clattering roar, {_CLOSE}",
        "Old off-road diesel engine starting, slow cranking, knocks into life, close-mic, dry",
        "Old off-road diesel engine shutting off, last heavy knocks and a shudder, close-mic, dry",
    ),
    "longhaul": (
        f"Big highway truck diesel engine idling, slow heavy clatter and deep rumble, {_CLOSE}",
        f"Big highway truck diesel engine held at low revs, deep pulling growl, {_CLOSE}",
        f"Big highway truck diesel engine held at medium revs, heavy droning roar with turbo whistle, {_CLOSE}",
        f"Big highway truck diesel engine held at top revs, full load roar with loud turbo whistle, {_CLOSE}",
        "Big truck diesel engine starting, long heavy cranking, rumbles into a slow idle, close-mic, dry",
        "Big truck diesel engine shutting off, heavy rumble shudders to a stop, close-mic, dry",
    ),
    "slabside": (
        f"Heavy delivery truck diesel engine idling, gruff tight knocking with fan noise, {_CLOSE}",
        f"Heavy delivery truck diesel engine held at low revs, gruff knocking pull, {_CLOSE}",
        f"Heavy delivery truck diesel engine held at medium revs, loud gruff drone and fan roar, {_CLOSE}",
        f"Heavy delivery truck diesel engine held at top revs, straining roar and fan noise, {_CLOSE}",
        "Delivery truck diesel engine starting, short cranking, knocks into a gruff idle, close-mic, dry",
        "Delivery truck diesel engine shutting off, knocking stops with a rattle, close-mic, dry",
    ),
    "thimble": (
        f"Large wind-up clockwork motor turning slowly, regular tin gear ticking, {_CLOSE}",
        f"Wind-up clockwork toy motor at low steady speed, quick tin ratchet ticking and spring whir, {_CLOSE}",
        f"Wind-up clockwork toy motor running fast and steady, whirring tin gears rattling, {_CLOSE}",
        f"Wind-up clockwork toy motor at top steady speed, buzzing tin gears and a high whir, {_CLOSE}",
        "Wind-up toy key turned four clicks, then the spring motor is released and whirs, close-mic, dry",
        "Clockwork motor running down, ticking slower and slower until it stops, close-mic, dry",
    ),
    "bulwark": (
        f"Enormous tank diesel engine idling, very deep slow rumble with heavy metal clatter, {_CLOSE}",
        f"Enormous tank diesel engine held at low revs, massive deep growl, {_CLOSE}",
        f"Enormous tank diesel engine held at medium revs, thundering deep drone, {_CLOSE}",
        f"Enormous tank diesel engine held at high revs, thundering full power roar, {_CLOSE}",
        "Enormous tank diesel engine starting, slow heavy cranking, thunders into a deep idle, close-mic, dry",
        "Enormous tank diesel engine shutting off, deep rumble dies with a heavy clank, close-mic, dry",
    ),
    "forkful": (
        f"Electric forklift idling, low steady electric hum with a faint hydraulic pump, {_CLOSE}",
        f"Electric forklift driving slowly at steady speed, low motor whine and hydraulic hum, {_CLOSE}",
        f"Electric forklift driving at medium steady speed, rising motor whine and gear hum, {_CLOSE}",
        f"Electric forklift driving at full steady speed, loud motor whine and gear howl, {_CLOSE}",
        "Electric forklift switched on, heavy relay clunk and a rising electric hum, close-mic, dry",
        "Electric forklift switched off, relay clunk and hum fading out, close-mic, dry",
    ),
    "skiff": (
        f"Small ducted fan spinning slowly, soft steady airy whir, {_CLOSE}",
        f"Ducted fan at low steady thrust, airy hum and rushing air, {_CLOSE}",
        f"Ducted fan at medium steady thrust, strong rushing air and motor whine, {_CLOSE}",
        f"Ducted fan at full steady thrust, powerful whooshing howl, {_CLOSE}",
        "Ducted fan spinning up from standstill, whine and air rushing in, close-mic, dry",
        "Ducted fan winding down to a stop, whine and air dying away, close-mic, dry",
    ),
}

# "Held at medium revs" often came back as somebody revving the motor. These ask for one steady note.
_TAIL = "flat steady pitch, close-mic"
_DRONES = {
    "dustmite": (
        f"Monotone drone of a small go-kart engine at constant low speed, dry popping exhaust, {_TAIL}",
        f"Monotone buzzing drone of a small go-kart engine at constant speed, rattling dry exhaust, {_TAIL}",
        f"Monotone screaming drone of a small go-kart engine at constant full speed, tinny angry exhaust, {_TAIL}",
    ),
    "zipline": (
        f"Monotone steady whine of a small electric motor at constant low speed, faint gear noise, {_TAIL}",
        f"Monotone steady whine of a small electric motor at constant speed, buzzing plastic gears, {_TAIL}",
        f"Monotone screaming whine of a small electric motor at constant full speed, {_TAIL}",
    ),
    "brickhouse": (
        f"Monotone low drone of a V8 engine on a test bench at constant speed, deep throaty exhaust hum, {_TAIL}",
        f"Monotone drone of a V8 engine on a test bench at constant speed, loud muscular exhaust growl, {_TAIL}",
        f"Monotone roar of a V8 engine on a test bench at constant full speed, loud open exhaust, {_TAIL}",
    ),
    "nightshift": (
        f"Monotone drone of a six-cylinder sports car engine cruising at constant speed, smooth raspy exhaust hum, {_TAIL}",
        f"Monotone howl of a six-cylinder sports car engine on a test bench at constant speed, smooth metallic exhaust, {_TAIL}",
        f"Monotone high scream of a six-cylinder racing engine on a test bench at constant full speed, metallic howl, {_TAIL}",
    ),
    "big_gulch": (
        f"Monotone drone of a supercharged V8 on a test bench at constant low speed, brutal open exhaust and blower whine, {_TAIL}",
        f"Monotone roar of a supercharged V8 on a test bench at constant speed, open exhaust and blower whine, {_TAIL}",
        None,
    ),
    "ridgeback": (
        f"Monotone drone of a four-cylinder diesel engine at constant low speed, gruff knocking, {_TAIL}",
        f"Monotone drone of a four-cylinder turbo diesel engine at constant speed, gruff rattling growl, {_TAIL}",
        f"Monotone roar of a four-cylinder turbo diesel engine at constant full speed, hard clatter, {_TAIL}",
    ),
    "longhaul": (
        f"Monotone drone of a big truck diesel engine at constant low speed, deep pulling growl, {_TAIL}",
        f"Monotone drone of a big truck diesel engine at constant speed, heavy growl and turbo whistle, {_TAIL}",
        f"Monotone roar of a big truck diesel engine at constant full speed, loud turbo whistle, {_TAIL}",
    ),
    "slabside": (
        f"Monotone drone of a bus diesel engine at constant low speed, gruff tight knocking, {_TAIL}",
        f"Monotone drone of a bus diesel engine at constant speed, gruff growl and fan roar, {_TAIL}",
        f"Monotone roar of a bus diesel engine at constant full speed, straining growl and fan roar, {_TAIL}",
    ),
    "bulwark": (
        f"Monotone drone of a huge ship diesel engine at constant low speed, massive deep growl, {_TAIL}",
        f"Monotone thundering drone of a huge tank diesel engine at constant speed, {_TAIL}",
        f"Monotone thundering roar of a huge tank diesel engine at constant full speed, {_TAIL}",
    ),
}

# The note every loop is brought to, in Hz: how often the motor fires (cylinders / 2 per turn), or the whine of an
# electric one. Takes are searched for a note within half an octave of it and then played a little faster or slower.
_NOTES = {
    "dustmite": (22, 48, 85, 140),
    "zipline": (120, 260, 520, 950),
    "brickhouse": (50, 95, 170, 280),
    "nightshift": (45, 100, 190, 300),
    "big_gulch": (52, 90, 160, 265),
    "ridgeback": (28, 56, 100, 155),
    "longhaul": (30, 54, 84, 122),
    "slabside": (36, 66, 108, 165),
    "thimble": (7, 14, 28, 55),
    "bulwark": (42, 74, 118, 172),
    "forkful": (125, 200, 300, 450),
    "skiff": (90, 120, 165, 240),
}
_SPEEDS = ("idle", "low", "mid", "high")
_LEVELS = (-6, -3, -1, 0)


# Every motor again as stretches of tape, see motors.py: long pulls through the revs, and notes that hold. The game runs
# along them, and that is what one hears; the loops above serve the motors that are not in this list, and as held notes.
_TAPES = {
    "brickhouse": [
        ("tzmCu1alar7fAUrJL7Ly", 0.15, 3.3, [(0.15, 56), (0.5, 80), (1, 130), (1.5, 190), (2.2, 258), (3.3, 265)]),
        ("tzmCu1alar7fAUrJL7Ly", 3.7, 7, [(3.6, 283), (5, 318), (7, 318)]),
        ("JLblkBToohwxpUw44UTF", 0.4, 3.4, [(0.5, 88), (1, 130), (2, 181), (3, 279), (3.4, 321)]),
        ("JLblkBToohwxpUw44UTF", 3.9, 6.6, [(3.8, 244), (6.6, 298)]),
        ("PqqiuWRTGBBsGB4aDzjk", 0.1, 7.6, [(0, 100), (2, 105), (2.5, 108), (3, 150), (3.5, 190), (4, 178), (5, 195), (6, 217), (7, 235), (7.6, 243)]),
        ("UUm3ZPaTODTnSQDTtB7Y", 0.1, 6.2, [(0, 105), (1.3, 140), (2.5, 163), (3, 151), (4.2, 205), (4.6, 260), (5.2, 302), (5.7, 330), (6.3, 332)]),
        ("lEt3Pwsa71F38oiIccX0", 0.1, 1.7, [(0, 74), (1.7, 74)]),
        ("e9sWlJDSldKfSXfPuFi6", 0.25, 9.2, [(0, 152), (10, 150)]),
        ("7jFdla2r0snmyzr2ZJmN", 1.9, 9.5, [(1.7, 300), (10, 300)]),
    ],
    "big_gulch": [
        ("9ITc2zCQ7jxAjB03QlFO", 0.1, 5.4, [(0, 125), (1.9, 125), (3.5, 260), (5.4, 260)]),
        ("LxcfkedRaja3eDHqTXDC", 0.6, 9.5, [(1, 93), (1.8, 109), (3, 109), (4, 179), (5, 232), (5.5, 249), (5.7, 235), (9.5, 235)]),
        ("T4rpiYkBfQGNgVpn1Ppq", 0.1, 7.1, [(0, 110), (0.6, 110), (0.8, 144), (1, 179), (2, 221), (3, 249), (4, 256), (7.1, 252)]),
        ("vIfQNn2Qv69Oh2rxZrxx", 0.8, 9.2, [(0, 128), (10, 129)]),
        ("P5lwv4pdOi8BzhW2UfWj", 1.3, 9.8, [(1, 214), (10, 220)]),
    ],
    "nightshift": [
        ("SVzLo4hp8BmPUDyujbgm", 0.05, 5, [(0, 98), (1.2, 100), (1.8, 125), (2.3, 185), (3, 235), (4, 268), (5, 292)]),
        ("gZkRts6VYhtDnnBmCT2A", 0.1, 4.6, [(0, 60), (0.75, 101), (1.75, 108), (2.25, 129), (2.75, 159), (3.25, 211), (3.75, 252), (4.25, 302), (4.6, 320)]),
        ("3oBFBJqk71NltsxaGsI0", 0.25, 5.1, [(0.25, 94), (1.75, 151), (2.8, 175), (5.1, 290)]),
        ("66cDlhyZNCxXPmjQPQu7", 2.2, 3.1, [(2.2, 112), (3.1, 302)]),
        ("66cDlhyZNCxXPmjQPQu7", 3.5, 5, [(3.5, 216), (5, 286)]),
        ("39y75FCALGYjzwShyjoi", 1.6, 9, [(1, 146), (5, 143), (9, 140)]),
        ("5N8T1pvtXSIsk1xgQzur", 0.1, 9.8, [(0, 116), (2.4, 118), (3.2, 130), (7.7, 131), (8.2, 124), (10, 124)]),
    ],
    "dustmite": [
        ("ZjocC1JWFgTrC34Qvk9u", 0.05, 4, [(0, 108), (0.5, 158), (4, 160)]),
        ("o6B7vo8YpExe3rWc91K5", 0.05, 4.5, [(0, 87), (1.5, 112), (3, 160), (4.5, 160)]),
        ("ZK08uRSv7npRQhthQelg", 3, 6, [(3, 88), (6, 88)]),
        ("Q3BDi9xggY8tCa4yosIS", 0.2, 6, [(0.2, 80), (6, 80)]),
        ("vnHIuoWKud3Q0cT5nxG8", 4, 8.3, [(4, 67), (8.3, 67)]),
        ("WxtYtoWga9LDUayRRYD9", 2.7, 9.9, [(2.7, 72), (4, 78), (6, 78), (6.3, 80), (6.8, 75), (10, 81)]),
        ("5rw9JXIMb6amCimw7t6v", 3.4, 6.6, [(3.4, 74), (4, 82), (5, 87), (6, 102), (6.6, 125)]),
        ("engine/dustmite/low", 2), ("engine/dustmite/mid", 1), ("engine/dustmite/high", 1),
    ],
    "zipline": [
        ("2FXBiuMqfGjYtMAQY2Yn", 0.1, 5.4, [(0.1, 45), (1, 108), (2, 130), (3, 178), (4, 225), (4.3, 250), (5.4, 292)]),
        ("2FXBiuMqfGjYtMAQY2Yn", 5.6, 8.5, [(5.6, 240), (7, 265), (8.5, 288)]),
        ("FT0ZvbCXt3B69PBfo24K", 0.3, 2.5, [(0.3, 88), (1, 140), (2, 198), (2.5, 228)]),
        ("FT0ZvbCXt3B69PBfo24K", 4.1, 7.7, [(4.1, 198), (5.4, 251), (7, 302), (7.7, 330)]),
        ("pLvazO3Fgk42ksEX1AeA", 2.9, 7, [(2.9, 135), (4, 163), (5, 181), (5.5, 205), (7, 326)]),
        ("catvkruJtGrSPmatXoOI", 0.75, 3.2, [(0.75, 85), (3.2, 168)]),
        ("catvkruJtGrSPmatXoOI", 4.2, 6.2, [(4.2, 235), (6.25, 336)]),
        ("LbI02N1DnliD542h33Bi", 0.2, 9.4, [(0, 193), (10, 192)]),
        ("V5Condb5kuskeXsPKxb8", 0.1, 9.9, [(0, 227), (10, 227)]),
    ],
    # The ticking of the spring is too slow for a note: three octaves up it is one.
    "thimble": [
        ("engine/thimble/idle", 8), ("engine/thimble/low", 8), ("engine/thimble/mid", 8), ("engine/thimble/high", 8),
    ],
    "forkful": [
        ("E1pqx12y6zzzk3GFRiKJ", 0.05, 7.4, [(0, 121), (1.3, 125), (2, 198), (2.5, 232), (3.5, 256), (4.2, 267), (7.5, 267)]),
        ("wzPxrYTdCpjBq1LxtNnp", 0.05, 5, [(0, 48), (1, 120), (5, 120)]),
        ("e0eFJMwwZIhLl20V55bq", 1, 3.3, [(1, 250), (3.3, 420)]),
        ("DFgY18OHoN1fp7aI7BFi", 0.7, 9.2, [(0.5, 143), (10, 143)]),
    ],
    "skiff": [
        ("hPfRCEiIPyMqV8iZR209", 0.1, 7, [(0, 55), (2, 65), (3, 92), (5, 114), (6, 117), (7, 139)]),
        ("WqzEc0l8VnGjcL75fjyO", 0.05, 5, [(0, 59), (2, 120), (5, 120)]),
        ("r2xqpdnzpt0fns67ulT4", 0.1, 9.9, [(0, 82), (2.9, 82), (3.3, 79), (6, 77), (10, 77)]),
        ("zSeYCphzC56Sdc9whlEh", 0.1, 9.9, [(0, 106), (5, 108), (10, 111)]),
    ],
    "longhaul": [("engine/longhaul/low", 1), ("engine/longhaul/idle", 1), ("engine/longhaul/mid", 1), ("engine/longhaul/high", 1)],
    "slabside": [("engine/slabside/low", 1), ("engine/slabside/idle", 1), ("engine/slabside/mid", 1), ("engine/slabside/high", 1), ("hUoQKCiqfn2LiE2l4szt", 1.6, 6, [(1.6, 70), (6, 71)])],
    "bulwark": [("engine/bulwark/low", 1), ("engine/bulwark/idle", 1), ("engine/bulwark/mid", 1), ("engine/bulwark/high", 1)],
    "ridgeback": [("engine/ridgeback/low", 1), ("engine/ridgeback/idle", 1), ("engine/ridgeback/mid", 1), ("engine/ridgeback/high", 1)],
}

# Loops that are put together differently, see cut.py.
_SPECIAL = {
    # No take of the idle holds its speed: the slow drone with every second beat weaker does.
    # The take of low and mid: the one that asked for an idle pops at random, up to 6 dB, and one hears it come round.
    "engine/dustmite/idle": {"takes": ["9VSPCHnKnpOsPRoPDevN"], "note": 46, "lope": 0.75},
    # The best take of its own holds still for one second only: the lower one, faster, does for five.
    "engine/dustmite/mid": {"takes": ["9VSPCHnKnpOsPRoPDevN"]},
    # The generator has no idea of revs: "full speed" often came back lower than "low speed", and a search for the
    # wanted note then found an overtone, so that the motor seemed to slow down while it sped up. For these the note
    # that an ear hears in the take was measured (`own`) and the take is played as much faster as it needs.
    # Its own idle is a dark hum without the lumps: the drone of the other loops at half speed brings them.
    "engine/brickhouse/idle": {"takes": ["RXSDPZ01WhJdGEQ0RYZG"], "with": [("UZMCsw66I9jyOIw1GKzR", 105.6, 0)]},
    "engine/brickhouse/low": {"takes": ["UZMCsw66I9jyOIw1GKzR"], "own": 105.6},
    "engine/brickhouse/mid": {"takes": ["UZMCsw66I9jyOIw1GKzR"], "own": 105.6},
    "engine/brickhouse/high": {"takes": ["8Xjegoj4QbusFjHG3NbX"], "own": 169, "body": 0.2},
    "engine/nightshift/idle": {"takes": ["V0cgvs2xUpFMWjm78dRM"], "with": [("aOz3qZhkJiq9KiPCLQrC", 96.2, -5)]},
    # `with`: a second take under the first, so that the purr of the low loops grows into the howl of the high one.
    "engine/nightshift/low": {
        "takes": ["Cu3rdktY2dFu7dz5QPan"], "own": 110, "with": [("aOz3qZhkJiq9KiPCLQrC", 96.2, -5)],
    },
    "engine/nightshift/mid": {
        "takes": ["y8nftAnc4RREPtB1ZhZL"], "own": 150.7, "with": [("shqU1nTP3f93c3alPLvg", 132, 3)],
    },
    "engine/nightshift/high": {
        "takes": ["9ofa3S21474BVmnb0N8L"], "own": 159, "with": [("shqU1nTP3f93c3alPLvg", 132, -4)],
    },
    "engine/ridgeback/low": {"takes": ["mY4MYIQtLRfW8hUuPGZj"], "own": 77},
    "engine/ridgeback/mid": {"takes": ["0KFmFpL8tUlJTYgejXnH"], "own": 94},
    "engine/ridgeback/high": {"takes": ["0KFmFpL8tUlJTYgejXnH"], "own": 94},
    "engine/bulwark/low": {"takes": ["a2Otp1iwpB85bvLirwIS"], "own": 78},
    "engine/bulwark/mid": {"takes": ["OfH6ZCDStbauuP6nTdKf"], "own": 114},
    "engine/bulwark/high": {"takes": ["OfH6ZCDStbauuP6nTdKf"], "own": 114},
    "engine/longhaul/low": {"takes": ["eT4sKyyzffkS80fBT0Li"], "own": 56.8},
    "engine/longhaul/mid": {"takes": ["eT4sKyyzffkS80fBT0Li"], "own": 56.8},
    "engine/longhaul/high": {"takes": ["zRBovObGepMxBcs9Qomc"], "own": 68},
    "engine/slabside/idle": {"takes": ["qSwXDU171hWFYhYmyMAr"], "own": 44},
    "engine/slabside/low": {"takes": ["nSytmlSPI89Wr61IYzv0"], "own": 86},
    "engine/slabside/mid": {"takes": ["1FO4yKKYOwjtOZcRWy8M"], "own": 116},
    "engine/slabside/high": {"takes": ["JQzjtMzcqBBeekqcXrXR"], "own": 166, "with": [("w6KzJVzgKu6pCximctUB", 116.2, -5)]},
    # Electric motors: what rises is the whine. It lies at four times the note for the small motor and at the note and
    # its octave for the forklift.
    "engine/zipline/idle": {"takes": ["2dvJfMlPyOjbII0N1oAN"], "own": 144},
    "engine/zipline/low": {"takes": ["Ml0wc76vTkjZjjNmElpH"], "own": 200, "track": 266},
    "engine/zipline/mid": {"takes": ["8qX6O9fqNJj3PXsK56kv"], "own": 430.5, "track": 287},
    "engine/zipline/high": {"takes": ["vklhFjJZJzAyxwSIZ5r0"], "own": 966, "track": 241.5},
    "engine/forkful/idle": {"takes": ["TWL5hmcEqYKclunwvQRe"], "own": 233.5, "track": 117},
    "engine/forkful/low": {"takes": ["4layF0LsHeGbxoRJMK02"], "own": 221},
    "engine/forkful/mid": {"takes": ["bmfCIaAz1HQGp7AeFoKU"], "own": 278},
    "engine/forkful/high": {"takes": ["M4MgkMAPOHXiMV03Cj8l"], "own": 219, "body": 0.3},
    "engine/skiff/mid": {"takes": ["ZZjyx8v3ixoMNHQYczdt"], "own": 120},
    "engine/skiff/high": {"takes": ["ZZjyx8v3ixoMNHQYczdt"], "own": 120},
    **{
        f"engine/thimble/{speed}": {"takes": ["vXwUXYgzjmVDIjTlgv63"], "whir": ("U2ELeurwLc1J2yAzydkx", level)}
        for speed, level in (("idle", -22), ("low", -17), ("mid", -13), ("high", -9))
    },
    # No start of these three had a motor in it. Their idle loops, played as motors that get going and run down, do.
    "engine/dustmite/start": {
        "takes": ["eTxSIBTLHhigYIlwv3Q6"], "fade": 0.5,
        "spin": [(0, 0.2), (0.12, 0.55), (0.25, 0.3), (0.4, 0.6), (0.6, 1.7), (0.8, 1.9), (1.4, 1.05), (2.0, 1.0)],
    },
    "engine/skiff/start": {
        "takes": ["Bq6rgrjYQybO0okmDrNH"], "fade": 0.5, "spin": [(0, 0.05), (0.3, 0.2), (1.1, 0.8), (1.5, 0.76), (2.1, 0.76)],
        "add": [("ui/toggle_on", 0.0, -5, 0.75)],
    },
    # The relay that switches a forklift on and off: without it the hum comes from nowhere.
    "engine/forkful/start": {
        "takes": ["TWL5hmcEqYKclunwvQRe"], "fade": 0.5, "spin": [(0, 0.05), (0.15, 0.08), (0.7, 0.59), (0.9, 0.535), (1.5, 0.535)],
        "add": [("engine/shift", 0.0, -2, 0.85)],
    },
    "engine/forkful/stop": {
        "takes": ["TWL5hmcEqYKclunwvQRe"], "fade": 0.4, "spin": [(0, 0.535), (0.2, 0.43), (0.7, 0.16), (1.1, 0.04)],
        "add": [("engine/shift", 0.0, -5, 0.8)],
    },
    "engine/skiff/stop": {
        "takes": ["Bq6rgrjYQybO0okmDrNH"], "fade": 0.4, "spin": [(0, 0.76), (0.4, 0.5), (1.0, 0.22), (1.7, 0.05)],
    },
}


def _loops(slug, prompts):
    for i, speed in enumerate(_SPEEDS):
        drone = (None, *_DRONES.get(slug, (None, None, None)))[i]
        asked = [p for p in (prompts[i], drone) if p]
        special = _SPECIAL.get(f"engine/{slug}/{speed}", {})
        if "lope" in special:
            asked = [_DRONES[slug][0]]
        yield sound(f"engine/{slug}/{speed}", ENGINE, 1, *asked, level=_LEVELS[i], **{"note": _NOTES[slug][i], **special})


def _moment(slug, moment, prompt, level):
    special = _SPECIAL.get(f"engine/{slug}/{moment}", {})
    # The loop of the motor plays already. A start that keeps its full level for two seconds is a second motor that
    # is switched off again; the ticks of a key that winds a spring up are no motor.
    way = {"fall": (0.6, 16)} if moment == "start" and slug != "thimble" else {}
    return sound(f"engine/{slug}/{moment}", RISE if special else WHOLE, 1, prompt, level=level, **way, **special)


SOUNDS = [
    entry
    for slug, (*loops, start, stop) in _MOTORS.items()
    for entry in (
        *_loops(slug, loops),
        _moment(slug, "start", start, -2),
        _moment(slug, "stop", stop, -5),
    )
] + [
    sound(f"engine/{slug}/tape", TAPE, len(stretches), tape=stretches) for slug, stretches in _TAPES.items()
] + [    # ---- turbo, blower, brakes, gears ----
    sound(
        "engine/turbo_spool", RISE, 2,
        "Turbine whine climbing quickly to a shriek, forced air roar",
        level=-8, takes=["bRniCwPuheElIrLuo8p3"], only=True, longest=1.4, punch=SOFT,
    ),
    sound(
        "engine/blowoff", HIT, 5,
        "Turbo blow-off valve, violent pressurized flutter, sharp chirping air burst, loud",
        level=-3, takes=["UiOaGaoEvgySyx4KmT3h"], only=True, longest=0.7, several=True, punch=TICK,
    ),
    sound(
        "engine/air_brake", HIT, 5,
        "Truck air brakes blasting, explosive pressurized hiss, heavy valve clunk, loud",
        "Big rig air dump, saturated, tight popping transient, long rushing hiss",
        level=-3, takes=["PXvsKxB7EHf18iNSwWsX", "QsDV5CBJ8QotDkwSAsHV"], only=True, longest=0.8, punch=TICK,
    ),
    sound(
        "engine/backfire", HIT, 6,
        "Race car exhaust backfire, gunshot bang with a crackling flame burst, extremely loud",
        takes=["4zGF68972zg3bCyA7aDU", "azlVg1J60mkaiDX6N9xT"], only=True, longest=0.5, several=True, punch=BLAST,
        plain=["azlVg1J60mkaiDX6N9xT"],
    ),
    # The crackle while a car pushes its motor: the heads of the best bangs.
    sound("engine/pops", HIT, 6, takes=["4zGF68972zg3bCyA7aDU", "L93Mncip7SB53KNxeqVP", "azlVg1J60mkaiDX6N9xT", "1Jr88utz8YCiQ1lG4AY6", "5tczMFD3tKGZfZJvqpMJ", "ptvZUnAyuGOKdRzdvQna"], longest=0.45, fade=0.3, fall=(0.01, 90)),
    sound(
        "engine/shift", HIT, 5,
        "Rifle-bolt gear change, saturated, tight snapping transient, steel clunk, very short",
        level=-10, takes=["isG8uR7XAOg9Iz3wSgqK"], only=True, longest=0.35, several=True, punch=SNAP,
    ),
    # ---- boost ----
    sound(
        "boost/start", HIT, 5,
        "Nitrous boost kicking in, explosive ignition crack, jet flame blast, deep overdriven thump, "
        "extremely loud",
        "Afterburner igniting, saturated and compressed, tight snapping transient, roaring rocket surge",
        level=2,
        takes=["oRCnQD3d80Tw2BLTV6j1", "ZosCP0dI8cx773ArHPkJ", "uFe2GEyLjqkJ9NXH54WV", "hv797s5ly0j0W8Qu91Ay"],
        only=True, longest=1, punch=BLAST, plain=["ZosCP0dI8cx773ArHPkJ"],
    ),
    sound(
        "boost/loop", LOOP, 1,
        "Rocket engine burning at one level, chest-thumping rumble and ripping flame, constant",
        takes=["4TqcTURVqSeXw1XHLMRY"], only=True, punch=ENDLESS_PUNCH,
    ),
    # The flame of the loop, running out of gas.
    sound("boost/end", RISE, 3, "Burning gas jet shut off at once, flame collapses with a short choked puff, close-mic, dry", takes=["K98kO7FS5NJQBmMKMx6y", "oGXoM4ktbS70JbJVbmYS"], level=-6, spin=[(0, 1.0), (0.15, 0.85), (0.4, 0.45), (0.8, 0.15)], fade=0.3),
    # ---- trouble ----
    sound(
        "engine/sputter", LOOP, 1,
        "Damaged muscle car idling rough, thumping misfires, exhaust popping, constant",
        level=-4, takes=["BQg3rDKSzfHCo52cgtBX"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "engine/rattle", LOOP, 1,
        "Loose steel plates shaking on a speeding truck, heavy clanking, crunchy, irregular, constant",
        level=-8, takes=["L9i79pXTGqovpUTmcyOb"], only=True, texture=True, length=10, thick=2, punch=ENDLESS_PUNCH,
    ),
    sound(
        "engine/steam", LOOP, 1,
        "Boiler leaking hard, thick low hiss and bubbling, constant",
        level=-8, takes=["7oIJzFahEB3q7URT2VSe"], only=True, punch=ENDLESS_PUNCH,
    ),
    # ---- tracks ----
    sound(
        "track/clatter", LOOP, 1,
        "Bulldozer crawling, hard metallic track clatter, grinding rollers, constant",
        level=-3, takes=["9Tid7lr9BfbztPUgcDZR"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound("track/clatter_fast", LOOP, 1, "Steel tank tracks rolling fast, rapid heavy metal link clatter and squeaking rollers, constant, close-mic, dry", level=-1),
    sound(
        "track/squeal", RISE, 4,
        "Tank tracks screeching in a hard turn, harsh steel on steel shriek, grinding rollers, loud",
        level=-7, takes=["g3bNb8dj9bOqFzIwy2PB", "4LbDFvelmrRlqWX4np2W"], only=True, longest=1, vary="copies",
        punch=SNAP,
    ),
    # ---- loader, claw, rig ----
    sound(
        "hydraulics/loop", LOOP, 1,
        "Hydraulic pump under load, low oily whine and gear growl, constant",
        level=-6, takes=["04YhMeGwKUb9k63Rsi2v"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "hydraulics/stop", HIT, 3,
        "Heavy hydraulic arm slamming to a stop, hard steel clunk, short pressure hiss, loud",
        "Excavator arm locking, saturated, tight metal thunk, valve snap",
        level=-6, takes=["in7bblZZ7tuaUfYFbPEt", "8d7MyfqcJK7KPbFA9qNL", "KEpAj5cO506v4YAqwJsR"], longest=0.5,
        punch=SNAP,
    ),
    sound(
        "hydraulics/grab", HIT, 4,
        "Steel forks ramming under a car, violent scrape and a heavy clamp slam, loud",
        level=-3, takes=["T67PeU7xy7dPsA80peLl"], only=True, longest=0.7, punch=SNAP,
    ),
    sound(
        "hydraulics/release", HIT, 4,
        "Latch blown open by hydraulics, saturated, tight snapping transient, pressure burst, metal rattle",
        level=-4, takes=["xTsQI1SJ7uDeN8dAdkQG"], only=True, longest=0.8, punch=SNAP,
    ),
    sound(
        "hydraulics/throw", HIT, 4,
        "Catapult hurling a car, massive spring snap, heavy steel arm slam, whooshing air, extremely loud",
        "Hydraulic ejector firing, saturated and compressed, tight cracking transient, deep punch, rushing "
        "whoosh",
        takes=["Gm606SH5vTVS6nZ95pXk", "IcY0KTmlV8ctPPQa9poV", "TpSz4tRcfmnp5ycpWcMS"], only=True, longest=0.8,
        punch=CRASH, plain=["TpSz4tRcfmnp5ycpWcMS"],
    ),
    sound(
        "hydraulics/claw_fire", HIT, 3,
        "Harpoon gun firing, explosive pneumatic crack, steel cable whipping out fast, loud",
        takes=["RmHcPDZ2tQPPcbOiYvFE", "sDk5nfUhj0ls0tFPCF2q"], only=True, longest=0.8, punch=SNAP,
        plain=["RmHcPDZ2tQPPcbOiYvFE"],
    ),
    sound(
        "hydraulics/claw_catch", HIT, 4,
        "Steel grapple claw biting into a car, vicious metal clang, jaws locking, cable snapping tight, loud",
        "Bear trap slamming shut on steel, saturated, tight snapping transient, heavy clank, chain jerk",
        level=-2,
        takes=["wSqBgRjUeaCQLuwve0D5", "vhIdJ54xOXSkjNniYHx3", "kJVmra36pq7rZeN9CsXg", "glAYEOL1ZQR66Am0NeNz"],
        longest=0.7, punch=CRASH, plain=["wSqBgRjUeaCQLuwve0D5", "vhIdJ54xOXSkjNniYHx3", "kJVmra36pq7rZeN9CsXg"],
    ),
    sound("hydraulics/winch", LOOP, 1, "Small electric winch reeling in a steel cable, steady grinding whir, constant, close-mic, dry", level=-7),
    sound(
        "engine/hitch", WHOLE, 3,
        "Trailer hitch blown loose, heavy steel latch bang, air hose popping, chain drop, loud",
        "Truck coupling unlocking, saturated, tight clanking transient, pressure burst",
        level=-1, takes=["q4yHEhjawLYqcdNQwSm9", "V1t3Nupetj5MizwagmPZ", "GRLEZMgK7y425QoZABqg"], longest=0.8,
    ),
    sound(
        "engine/hop", HIT, 4,
        "Massive steel spring released, saturated, tight snapping transient, twanging recoil, air burst",
        level=-3, takes=["HuR7LtbyHPHjfMgxiptz"], only=True, longest=0.7, vary="copies", punch=SNAP,
    ),
    sound(
        "engine/flip", WHOLE, 3,
        "Car flung over and slammed back on its wheels, whoosh, heavy suspension crash, rattling steel, loud",
        level=-5, takes=["xgO3EsuNHJlDxmxyiu9y", "SDkDKDXI8QW32k692KzW"], only=True, longest=0.8, punch=SNAP,
    ),
]
