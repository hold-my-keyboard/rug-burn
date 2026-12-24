# Roadmap

A plan, not a promise. Each step has something that tells when it is done. The details with numbers and places in the code
are in [TODO.md](TODO.md).

## Now: 0.1, the test

Everything of the [design brief](docs/BRIEF.md) is in the game and works together: six classes with twelve cars, garage,
the bedroom with all its levels, four modes, bots, network, ray tracing in four quality tiers. It is good to look at and
fun to break. It is not finished, and this page says what comes next.

## 0.2: Fun to drive

Most of it is done since December 2026: all twelve cars drive like heavy cars instead of light toys, tracks are wide and open
like a funnel, the guns help with the aim, and there are sliders for all of it
([what changed](README.md#the-third-pass-how-it-drives)). Still to come:

- What people say after driving it by hand, worked into the numbers.
- Rails that hold a car whose driver looks at something else.
- No more spots where a car that was thrown there stays stuck. Those it can drive or fall into are gone.

*Done when* no test is ignored any more, a car falls less than once in a four-minute race, and somebody who plays it for the
first time wants a second round.

## 0.3: Runs at your place too

- A first release to download, so nobody has to build it.
- Windows.
- Measured on real RTX 20, 30, 40 and 50 cards and on AMD, and the presets corrected.
- DLSS for those who have it.
- Checks on GitHub for every change.

*Done when* somebody who has never seen the code plays a match within five minutes.

## 0.4: Sounds as good as it looks

The mixer, the gears of the motors and music that follows the match are done since December 2026
([what changed](README.md#the-second-pass-the-sound)). Still to come:

- All sounds and all music once more, as something that may lie in this repository: recordings with other terms than those of
  the film, or better computed ones.
- One round through everything by a human ear, on headphones and on speakers. So far a machine has listened, and only to the
  recordings of the film.

*Done when* a fresh copy of this repository sounds like the film.

## 0.5: Friday evening online

- A match over the real internet with twelve people, and what breaks there repaired.
- A list of open games instead of typing an address.
- Watching: the television camera that made the film, for everybody.

*Done when* twelve people who sit in twelve places finish an evening.

## Later, if somebody wants it

- **A second room.** The bedroom is data plus building blocks (`crates/arena_bedroom/src/level`): a kitchen with a wet floor,
  a bathroom with a full tub, an attic at night.
- Loaders that build: walls of blocks, bridges out of rulers.
- Two players on one screen.
- A photo mode, and replays of the last minute.
- Rooms, cars and stickers made by players.
