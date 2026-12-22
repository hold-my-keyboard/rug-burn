"""Motors: `engine/<slug of the shell>/<idle|low|mid|high|start|stop>`, and what belongs to them.

The four loops are the same motor at four speeds. `hz` in the manifest is the note that rises with the motor speed, so
a mixer can play any speed: pick the two loops around it and play each at `wanted / hz`.
"""

from .model import ENGINE, HIT, LOOP, RISE, WHOLE, sound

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
] + [    # ---- turbo, blower, brakes, gears ----
    sound("engine/turbo_spool", RISE, 2, "Turbocharger spooling up, airy whistle rising fast in pitch, close-mic, dry", level=-8),
    # The hiss of the air brake, smaller and shorter: the takes made for this one had no hiss.
    sound("engine/blowoff", HIT, 5, "Turbo blow-off valve releasing pressure, short sharp airy sneeze, close-mic, dry", takes=["Av2E63GJ40DgpFBQ201q", "YVAHownO415DUhnx3EfK"], level=-3, speed=1.45, low=350, longest=0.45, fade=0.35),
    sound("engine/air_brake", HIT, 5, "Truck air brake releasing, loud sharp pressurized hiss, close-mic, dry", level=-3),
    sound("engine/backfire", HIT, 6, "Exhaust backfire, one sharp explosive pop with a short crackle, close-mic, dry", several=True),
    sound("engine/shift", HIT, 5, "Heavy gear lever shifted, solid mechanical clunk, close-mic, dry", level=-10, several=True, longest=0.45, fade=0.15),
    # ---- boost ----
    sound("boost/start", HIT, 5, "Nitro boost kicking in, sudden pressurized blast of burning gas, close-mic, dry", level=2),
    sound("boost/loop", LOOP, 2, "Nitro jet flame burning at full pressure, fierce steady roaring hiss, constant, close-mic"),
    # The flame of the loop, running out of gas.
    sound("boost/end", RISE, 3, "Burning gas jet shut off at once, flame collapses with a short choked puff, close-mic, dry", takes=["K98kO7FS5NJQBmMKMx6y", "oGXoM4ktbS70JbJVbmYS"], level=-6, spin=[(0, 1.0), (0.15, 0.85), (0.4, 0.45), (0.8, 0.15)], fade=0.3),
    # ---- trouble ----
    sound("engine/sputter", LOOP, 1, "Engine misfiring badly, coughing and sputtering irregularly, constant, close-mic, dry", level=-4),
    sound("engine/rattle", LOOP, 1, "Loose broken metal parts rattling on a shaking engine, constant, close-mic, dry", level=-8),
    sound("engine/steam", LOOP, 1, "Steam leaking from an overheated radiator, steady hiss and bubbling, constant, close-mic, dry", level=-8),
    # ---- tracks ----
    sound("track/clatter", LOOP, 1, "Steel tank tracks rolling slowly, regular heavy metal link clatter, constant, close-mic, dry", level=-3),
    sound("track/clatter_fast", LOOP, 1, "Steel tank tracks rolling fast, rapid heavy metal link clatter and squeaking rollers, constant, close-mic, dry", level=-1),
    sound("track/squeal", RISE, 4, "Steel tank track squealing under strain, short rusty metal screech, close-mic, dry", level=-7, vary="copies", below=14, longest=1.3, fade=0.5),
    # ---- loader, claw, rig ----
    sound("hydraulics/loop", LOOP, 1, "Hydraulic pump lifting a heavy load, straining steady whine, constant, close-mic, dry", level=-6, texture=True),
    sound("hydraulics/stop", HIT, 3, "Hydraulic cylinder reaching its end, short hiss and a steel clunk, close-mic, dry", level=-6),
    sound("hydraulics/grab", HIT, 4, "Steel forks sliding under a load, scrape and a solid clank, close-mic, dry", level=-3),
    sound("hydraulics/release", HIT, 4, "Heavy load set free from steel forks, hydraulic hiss and a drop, close-mic, dry", level=-4),
    sound("hydraulics/throw", HIT, 4, "Hydraulic catapult flinging a load, sudden hiss and a hard metal clack, close-mic, dry"),
    sound("hydraulics/claw_fire", HIT, 3, "Grapple claw shot out on a steel cable, pneumatic pop and a zipping wire, close-mic, dry"),
    sound("hydraulics/claw_catch", HIT, 4, "Steel claw snapping shut on something hard, metal clank and ratchet click, close-mic, dry", level=-2),
    sound("hydraulics/winch", LOOP, 1, "Small electric winch reeling in a steel cable, steady grinding whir, constant, close-mic, dry", level=-7),
    sound("engine/hitch", WHOLE, 3, "Trailer hitch unlocking, heavy steel latch clank and an air hose popping off, close-mic, dry", level=-1),
    sound("engine/hop", HIT, 4, "Strong steel spring released, quick springy boing with a pneumatic puff, close-mic, dry", level=-3, vary="copies"),
    sound("engine/flip", WHOLE, 3, "Toy car turned over and dropped back on its wheels, plastic flick and a bouncy landing, close-mic, dry", level=-5),
]
