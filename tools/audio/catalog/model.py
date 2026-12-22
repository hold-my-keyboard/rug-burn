"""What the catalogue says about one sound."""

from dataclasses import dataclass, field

# How a take is cut:
HIT = "hit"  # one event, starts with its attack
WHOLE = "whole"  # everything from the first to the last thing heard, for clatter and mechanisms
RISE = "rise"  # like WHOLE, but keeps a soft start: charging, spinning up
LOOP = "loop"  # endless, no pitch to speak of
ENGINE = "engine"  # endless, with a measured pitch that follows the motor
PLACE = "place"  # endless, stereo, long
VOICE = "voice"  # a spoken line
STING = "sting"  # stereo music with an end
TRACK = "track"  # stereo music that loops
TAPE = "tape"  # a motor that climbs, with the note it has at every moment, see motors.py
SCORE = "score"  # stereo music written down in countin.py and played on sounds out of the takes

# How hard a sound is made to hit: sets of the options of forge.py for `punch=`. All of them were picked by ear, against
# the same takes without them.
TAP = dict(snap=5, crack=(-9, 4500), scoop=2, bright=2, grit=6)
TICK = dict(snap=4, bright=2, grit=6)
SNAP = dict(snap=5, crack=(-8, 5000), boom=(120, 60, 0.12, -4), scoop=2, bright=2, grit=8)
CRASH = dict(snap=5, crack=(-8, 3000), boom=(110, 45, 0.2, -1), scoop=3, bright=2, grit=8)
TEAR = dict(snap=5, crack=(-8, 3500), scoop=3, bright=3, grit=8)
GUN = dict(snap=6, crack=(-3, 4500), boom=(170, 70, 0.07, -2), scoop=3, bright=3, grit=9)
CANNON = dict(snap=6, crack=(-4, 3600), boom=(150, 42, 0.28, 2), scoop=4, bright=3, grit=9)
BLAST = dict(snap=5, crack=(-6, 4200), boom=(130, 38, 0.34, 1), scoop=4, bright=3, grit=9)
BIG_BLAST = dict(snap=5, crack=(-6, 4200), boom=(120, 34, 0.5, 1), scoop=4, bright=3, grit=9)
SOFT = dict(snap=3, scoop=2, bright=2, grit=6)
SIGNAL = dict(snap=3, boom=(110, 55, 0.14, -5), scoop=1, bright=2, grit=6)
ENDLESS_PUNCH = dict(scoop=2, bright=2, grit=6)

ENDLESS = {LOOP, ENGINE, PLACE, TRACK}
STEREO = {PLACE, STING, TRACK, SCORE, VOICE}

# The first part of a name decides the group, and with it the loudness.
GROUPS = {
    "engine": "Engine",
    "boost": "Engine",
    "track": "Engine",
    "hydraulics": "Engine",
    "roll": "Ground",
    "skid": "Ground",
    "land": "Ground",
    "scrape": "Impact",
    "hit": "Impact",
    "prop": "Impact",
    "wreck": "Impact",
    "explosion": "Impact",
    "fire": "Impact",
    "weapon": "Weapon",
    "game": "Game",
    "ui": "Interface",
    "place": "Place",
    "voice": "Voice",
    "music": "Music",
}


@dataclass
class Sound:
    name: str
    kind: str
    # How many variations the game gets.
    want: int
    # What was asked for. Several wordings are allowed; every take remembers its own.
    prompts: list
    # Suggested level against the rest of the group, dB.
    level: float = 0.0
    # Chosen generations in order. "id" or "id#2" for the second event in the take. Empty: best by measurement.
    takes: list = field(default_factory=list)
    # Takes that must never be used.
    reject: list = field(default_factory=list)
    # Changes to how it is cut, see cut.py.
    cut: dict = field(default_factory=dict)

    @property
    def group(self):
        return GROUPS[self.name.split("/")[0]]


def sound(name, kind, want, *prompts, level=0.0, takes=(), reject=(), **cut):
    return Sound(name, kind, want, list(prompts), level, list(takes), list(reject), cut)
