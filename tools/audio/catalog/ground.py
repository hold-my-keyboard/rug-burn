"""Tyres on things: `roll/<surface>` and `skid/<surface>` for every core_sim::surface::GroundSurface
in snake case, landings and suspension."""

from .model import CRASH, ENDLESS_PUNCH, HIT, LOOP, SNAP, SOFT, TAP, sound

SOUNDS = [
    # ---- rolling: heard all the time, so these are quiet ----
    sound(
        "roll/hardwood", LOOP, 1,
        "Go-kart tires rolling fast over wooden floorboards, tight rattling rumble, constant",
        level=-6, takes=["miUnOeWisvYN9bl5jc2f"], only=True,
    ),
    sound(
        "roll/carpet", LOOP, 1,
        "Cart wheels rushing over short carpet, soft fuzzy friction, muted, constant",
        level=-8, takes=["ESf1vGKsUY0MqlvCuPec"], only=True,
    ),
    sound(
        "roll/fabric", LOOP, 1,
        "Wheels rushing over tight cotton bedsheets, zippy cloth friction, constant",
        level=-9, takes=["7QOqREAyhnKeNK3m9URQ"], only=True, punch=ENDLESS_PUNCH,
        texture=True, length=10,
    ),
    sound(
        "roll/plastic_track", LOOP, 1,
        "Skateboard wheels on a plastic ramp, low hollow roar, constant",
        level=-5, takes=["2VIR9BeWaSp40N4S3dpo"], only=True, texture=True, length=10, thick=2, punch=ENDLESS_PUNCH,
    ),
    sound(
        "roll/cardboard", LOOP, 1,
        "Wheels rolling over corrugated cardboard, hollow papery rumble, constant, close-mic, dry",
        level=-5, texture=True,
    ),
    sound(
        "roll/paper", LOOP, 1,
        "Wheels rolling fast over loose paper sheets, crisp dry rustle, constant",
        level=-5, takes=["8SX5BEXQmEc9vr52BD6g"], only=True, punch=ENDLESS_PUNCH,
        texture=True, length=10, thick=2,
    ),
    sound(
        "roll/metal", LOOP, 1,
        "Skateboard wheels rolling fast on a steel ramp, ringing hollow rumble, constant",
        level=-5, takes=["o4kdHq793vRsUSRGxqfg"], only=True,
    ),
    sound(
        "roll/hard_plastic", LOOP, 1,
        "Wheels rolling over rows of hard plastic studs, fast steady clattering buzz, constant, close-mic, "
        "dry",
        level=-5,
    ),
    sound(
        "roll/glass", LOOP, 1,
        "Hard wheels rolling fast over a glass table, slick bright glassy hum, constant",
        level=-8, takes=["WNBN2185eXVnvq6f4Vzo"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "roll/rubber", LOOP, 1,
        "Rubber tires rolling on a rubber mat, dull soft hum, constant, close-mic, dry",
        level=-9,
    ),
    sound(
        "roll/soda", LOOP, 1,
        "Tires rolling through sticky syrup, wet crackling peel, low, constant",
        level=-5, takes=["krplNbfxs4PRcdXCx8ho"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "roll/oil", LOOP, 1,
        "Wheels spinning in motor oil, slick wet smearing, constant",
        level=-5, takes=["H5jQ3h9XvFVO6XZS7YcU"], only=True, punch=ENDLESS_PUNCH,
    ),
    # Every take has a few squelches and long pauses: all four of them over each other, slower, are a wheel in glue.
    sound(
        "roll/glue", LOOP, 1,
        "Wheels turning in thick glue, stretchy sticky squelching, constant, close-mic, dry",
        level=-5, takes=["EB9g35nMBlPSnzn8kyAB"], only=True, texture=True, thick=3, speed=0.78, low=90,
        also=["WDWaQTcl7l8oAi1p7xK3", "otYBK5t46j43A5CEUeyw", "zTJJQPgZp3zQBId6Cbkl"],
    ),
    # ---- sliding ----
    sound(
        "skid/hardwood", LOOP, 1,
        "Rubber soles sliding hard over varnished floorboards, low crunchy scrub, gritty, one steady level, constant",
        level=-3, takes=["GOLqcNhlnwvDqmGKCp1Q"], only=True, texture=True, length=10, thick=2, high=6500, punch=ENDLESS_PUNCH,
    ),
    sound(
        "skid/carpet", LOOP, 1,
        "Heavy object dragged fast over carpet, rough fibrous rip, constant",
        level=-5, takes=["9VWWSA9cM7SV7WCsBLJ0"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "skid/fabric", LOOP, 1,
        "Rope sliding fast through heavy cloth, hissing friction, constant",
        level=-5, takes=["9jQGfOqJtmr8c4QHygnZ"], only=True, high=1600,
    ),
    sound(
        "skid/plastic_track", LOOP, 1,
        "Toy car tires drifting on plastic track, tight low rubber scrub, crunchy, one steady level, constant",
        level=-3, takes=["xXY4U918HCwCIRqfQPuv"], only=True, punch=ENDLESS_PUNCH,
        texture=True, length=10, thick=2,
    ),
    sound(
        "skid/cardboard", LOOP, 1,
        "Cardboard box dragged fast over concrete, rough papery grind, constant",
        level=-5, takes=["KoSdSlXwDV67JPhY5itS"], only=True, punch=ENDLESS_PUNCH,
    ),
    sound(
        "skid/paper", LOOP, 1,
        "Boot dragged over thick paper, coarse low rasp, constant",
        level=-5, takes=["7xIhrtiOU496DHTaKNGb"], only=True, texture=True, length=10, thick=2, punch=ENDLESS_PUNCH,
    ),
    sound(
        "skid/metal", LOOP, 1,
        "Tires sliding over sheet metal, gritty screech with a hollow rumble, constant",
        level=-3, takes=["yU3TpgSpQxCRIF0myqOo"], only=True, punch=ENDLESS_PUNCH,
        texture=True, length=10, thick=2,
    ),
    sound(
        "skid/hard_plastic", LOOP, 1,
        "Drifting tires on hard plastic, tight low rubber screech, constant",
        level=-5, takes=["MoelpDNNLfc4jvmI2G3Q"], only=True, punch=ENDLESS_PUNCH,
        texture=True, length=10, thick=2,
    ),
    sound(
        "skid/glass", LOOP, 1,
        "Rubber tires sliding on a glass table, low rubbery groan, no squeal, constant",
        level=-3, takes=["kp19fi0ko0tAAHUqDY8i"], only=True, texture=True, length=10, thick=2, punch=ENDLESS_PUNCH,
    ),
    sound(
        "skid/rubber", LOOP, 1,
        "Race car drifting on asphalt, burning tire screech, gritty, constant",
        level=-5, takes=["bP6LkIKvRo8MeKMHxMZn"], only=True, punch=ENDLESS_PUNCH,
        texture=True, length=10, thick=3,
    ),
    sound(
        "skid/soda", LOOP, 1,
        "Wet rubber dragged over tiles, thick squelching scrub, constant",
        level=-5, takes=["5ndK1sCiGjohYOG2aUGw"], only=True, texture=True, length=10, thick=2, punch=ENDLESS_PUNCH,
    ),
    sound(
        "skid/oil", LOOP, 1,
        "Tires spinning in thick oil, slick wet whirr, greasy spray, constant",
        level=-5, takes=["1P7q9zShHeJNaWAwB9Tt"], only=True,
    ),
    sound(
        "skid/glue", LOOP, 1,
        "Tires spinning in thick glue, wet sticky tearing, gooey spray, constant",
        level=-5, takes=["bpSCNQr2JsHpl7O5asDc"], only=True, punch=ENDLESS_PUNCH,
        texture=True, length=10, thick=2,
    ),
    # ---- landings ----
    sound(
        "land/light", HIT, 5,
        "RC car landing on a wooden floor, tight thump, suspension rattle, single hit",
        level=-5, takes=["r3TX37tSyHir6SMRHaAi"], only=True, longest=0.45,
    ),
    sound(
        "land/heavy", HIT, 5,
        "Heavy RC car slammed on a wooden floor, fat low thud with a rattle, single hit",
        level=3, takes=["QbwasdK1Kwp8uyKPgViq"], only=True, longest=0.7,
    ),
    sound(
        "land/soft_light", HIT, 4,
        "Metal toy dropped on a thick rug, saturated, short dull slam, loose parts rattling",
        level=-7, takes=["RrbF30JE20bgsp0r2eul", "zMUjn39mVDAwmRlGNb0R", "gP0YlzHgj3NzARqj91KR"], only=True,
        longest=0.4, punch=TAP, plain=["gP0YlzHgj3NzARqj91KR"],
    ),
    sound(
        "land/soft_heavy", HIT, 4,
        "Heavy body falling on a mattress, deep padded thump, single hit",
        takes=["stcA9BH41eHFGMyvHQSa"], only=True, longest=0.7, punch=SOFT,
    ),
    sound(
        "land/plastic_light", HIT, 4,
        "Metal toy slamming on plastic, saturated, tight snapping transient, hollow bounce",
        level=-5, takes=["rayPzlabWf6nyPnWuMfh", "d3UinkCXofrvV5TF0ROA"], only=True, longest=0.4, punch=TAP,
        plain=["d3UinkCXofrvV5TF0ROA"],
    ),
    sound(
        "land/plastic_heavy", HIT, 4,
        "Big plastic crate slammed down, saturated boom, single hit",
        level=2, takes=["xWmGoSoZsR7YsS6qtFu9", "kPEmBej14fP2q3EBGad4"], only=True, longest=0.7, punch=CRASH,
        plain=["kPEmBej14fP2q3EBGad4"],
    ),
    # ---- suspension ----
    sound(
        "land/squeak", HIT, 5,
        "Go-kart tires biting on a wooden floor, one short low rubber bark",
        level=-9, takes=["bww8Q5rUhQpyDhvbdVqF", "sf8ynjXKJ9KYbNUk7nh4"], only=True, longest=0.4, punch=SNAP,
    ),
    sound(
        "land/bottom", HIT, 5,
        "Car chassis hitting the road, deep bang with grinding metal, short",
        level=-3, takes=["3dXgvzLZQRHcHFvx1vL9"], only=True, longest=0.5, punch=SNAP,
    ),
    # ---- air cushion (a flat tyre slaps once per turn of the wheel: the mixer makes that itself) ----
    sound("roll/wind", LOOP, 1, "Strong wind rushing past at high speed, smooth and steady, constant", level=-8, texture=True, length=10),
    sound(
        "roll/air_cushion", LOOP, 1,
        "Powerful air blower skimming a surface, roaring air, flapping, constant",
        level=-6, takes=["FnJ4nkbxxC7NrxGJhQML"], only=True, punch=ENDLESS_PUNCH,
    ),
    # ---- wet and sticky, hanging cloth ----
    sound(
        "roll/splash", HIT, 5,
        "Tires hitting a deep puddle, heavy wet slap, short",
        level=-2, takes=["9QZ93wrlqqAkkIxvCxSe"], only=True, longest=0.6, punch=SNAP,
    ),
    sound(
        "roll/unstick", HIT, 4,
        "Boot pulled out of deep mud, saturated, heavy sucking pop",
        level=-5, takes=["egmapiG6JvmRrGX6BSEk"], only=True, longest=0.7,
    ),
]
