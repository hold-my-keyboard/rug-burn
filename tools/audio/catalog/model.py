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

ENDLESS = {LOOP, ENGINE, PLACE, TRACK}
STEREO = {PLACE, STING, TRACK}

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
