"""Tyres on things: `roll/<surface>` and `skid/<surface>` for every core_sim::surface::GroundSurface
in snake case, landings and suspension."""

from .model import HIT, LOOP, WHOLE, sound

_ROLL = {
    "hardwood": "Small hard rubber wheels rolling fast over hollow wooden floorboards, steady low rumble, constant, close-mic, dry",
    "carpet": "Wheels rolling through a thick shag rug, soft steady brushing rumble, constant, close-mic, dry",
    "fabric": "Wheels rolling over bed sheets, soft muffled cloth rustling, constant, close-mic, dry",
    "plastic_track": "Toy car wheels rolling fast on a hollow plastic track, smooth hollow plastic whir, constant, close-mic, dry",
    "cardboard": "Wheels rolling over corrugated cardboard, hollow papery rumble, constant, close-mic, dry",
    "paper": "Wheels rolling over thick paper pages, light crisp crinkling, constant, close-mic, dry",
    "metal": "Hard wheels rolling on a thin metal sheet, steady tinny rumble, constant, close-mic, dry",
    "hard_plastic": "Wheels rolling over rows of hard plastic studs, fast steady clattering buzz, constant, close-mic, dry",
    "glass": "Hard wheels rolling on a thick glass plate, smooth cold glassy rolling hiss, constant, close-mic, dry",
    "rubber": "Rubber tires rolling on a rubber mat, dull soft hum, constant, close-mic, dry",
    "soda": "Wheels rolling through a sticky puddle, wet tacky peeling sound, constant, close-mic, dry",
    "oil": "Wheels rolling through a slick oil puddle, smooth wet slurping, constant, close-mic, dry",
    "glue": "Wheels turning in thick glue, stretchy sticky squelching, constant, close-mic, dry",
}
_SKID = {
    "hardwood": "Rubber tires skidding across a varnished wooden floor, long continuous squeal, constant, close-mic, dry",
    "carpet": "Something heavy dragged sideways over a thick rug, rough brushing scrape, constant, close-mic, dry",
    "fabric": "Rubber dragged over stretched cloth, rough muffled rubbing, constant, close-mic, dry",
    "plastic_track": "Rubber tires squealing on smooth hard plastic, high squeaky chatter, constant, close-mic, dry",
    "cardboard": "Rubber scraping across cardboard, dry papery scrape, constant, close-mic, dry",
    "paper": "Rubber sliding on loose paper, dry crumpling and tearing, constant, close-mic, dry",
    "metal": "Rubber tires skidding on sheet metal, shrill squeal with metallic resonance, constant, close-mic, dry",
    "hard_plastic": "Rubber scraping over bumpy hard plastic, chattering rattling scrape, constant, close-mic, dry",
    "glass": "Rubber rubbing hard on wet glass, squeaky squealing, constant, close-mic, dry",
    "rubber": "Rubber sole dragged over a rubber mat, stuttering low squeaks, constant, close-mic, dry",
    "soda": "Wet tires sliding through spilled liquid, sticky splashing hiss, constant, close-mic, dry",
    "oil": "Tires spinning on an oily floor, slippery wet hiss, constant, close-mic, dry",
    "glue": "Tires tearing through thick glue, sticky ripping strands, constant, close-mic, dry",
}
_ROLL_FROM = {
    "hardwood": {"takes": ["nM4ge1AWjHo0EOTsvs8C"]},
    # Every take has a few squelches and long pauses: all four of them over each other, slower, are a wheel in glue.
    "glue": {"takes": ["EB9g35nMBlPSnzn8kyAB"], "also": ["WDWaQTcl7l8oAi1p7xK3", "otYBK5t46j43A5CEUeyw", "zTJJQPgZp3zQBId6Cbkl"], "thick": 3, "speed": 0.78, "low": 90},
}
# The take for cloth was full of holes: the rug, duller.
_SKID_FROM = {"fabric": {"takes": ["22dxdo7ZydPMAoFJ0cZA"], "speed": 0.82, "high": 1600}}
# These come back with pauses or swells in them. Wood and rug are what the player drives on all the time: they must run
# evenly, or every loop is a rhythm.
_PATCHY = ("cardboard", "paper", "soda", "oil", "hardwood", "carpet", "glue")
# Quiet by nature, and the player hears the first two all the time.
_ROLL_LEVEL = {"hardwood": -6, "carpet": -8, "fabric": -9, "rubber": -9, "glass": -8}

SOUNDS = (
    [
        sound(f"roll/{s}", LOOP, 1, p, level=_ROLL_LEVEL.get(s, -5), texture=s in _PATCHY, **_ROLL_FROM.get(s, {}))
        for s, p in _ROLL.items()
    ]
    + [
        sound(f"skid/{s}", LOOP, 1, p, level=-3 if s in ("hardwood", "plastic_track", "metal", "glass") else -5, texture=True, **_SKID_FROM.get(s, {}))
        for s, p in _SKID.items()
    ]
    + [
        # ---- landings ----
        sound("land/light", HIT, 5, "Small toy car landing on its wheels on a wooden floor, light rattling knock, single hit, close-mic, dry", level=-5),
        sound("land/heavy", HIT, 5, "Heavy vehicle landing hard on a hollow wooden floor, deep thud with rattling parts, single hit, close-mic, dry", level=3),
        sound("land/soft_light", HIT, 4, "Small toy car landing on a thick rug, soft muffled thump, single hit, close-mic, dry", level=-7),
        sound("land/soft_heavy", HIT, 4, "Heavy vehicle landing on a mattress, deep soft whump with creaking springs, single hit, close-mic, dry"),
        sound("land/plastic_light", HIT, 4, "Small toy car landing on a hollow plastic ramp, short plastic clack, single hit, close-mic, dry", level=-5),
        sound("land/plastic_heavy", HIT, 4, "Heavy toy truck landing on a hollow plastic ramp, loud plastic slam and flex, single hit, close-mic, dry", level=2),
        # ---- suspension ----
        sound("land/squeak", HIT, 5, "Small steel spring compressing, short dry squeak, close-mic, dry", level=-12, reject=["4nKRMw4OPSPJt4IUyhjq#2"]),
        sound("land/bottom", HIT, 5, "Car suspension bottoming out, hard dull metal thunk, close-mic, dry", level=-3),
        # ---- air cushion (a flat tyre slaps once per turn of the wheel: the mixer makes that itself) ----
        sound("roll/air_cushion", LOOP, 1, "Air rushing out under a hovercraft skirt, steady fluttering low airflow, constant, close-mic, dry", level=-6),
        # ---- wet and sticky, hanging cloth ----
        sound("roll/splash", HIT, 5, "Small heavy object driving into a shallow puddle, short wet splash, close-mic, dry", level=-2),
        sound("roll/unstick", HIT, 4, "Something pulled out of thick glue, stretchy sticky pop, close-mic, dry", level=-5),
    ]
)
