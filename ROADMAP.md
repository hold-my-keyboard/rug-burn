# Roadmap

A plan, not a promise. Each step has something that tells when it is done. The details with numbers and places in the code
are in [TODO.md](TODO.md).

## Now: 0.1, the test

Everything of the [design brief](docs/BRIEF.md) is in the game and works together: six classes with twelve cars, garage,
the bedroom with all its levels, four modes, bots, network, ray tracing in four quality tiers. It is good to look at and
fun to break. It is not finished, and this page says what comes next.

## 0.2: Stay on the track

The faults everybody meets in the first half hour.

- Cars stay on banked curves and spirals at full speed.
- A wide way into the drawer road, so that a race does not jam there.
- No more pockets that swallow a car, and nobody lies on the roof for longer than five seconds.
- Wider ramps at the chair.

*Done when* no test is ignored any more and a car falls less than once in a four-minute race.

## 0.3: Runs at your place too

- A first release to download, so nobody has to build it.
- Windows.
- Measured on real RTX 20, 30, 40 and 50 cards and on AMD, and the presets corrected.
- DLSS for those who have it.
- Checks on GitHub for every change.

*Done when* somebody who has never seen the code plays a match within five minutes.

## 0.4: Sounds as good as it looks

Half of it is done since December 2026: new recordings, motors, music that follows the match, a new balance
([what changed](README.md#since-that-night)). Still to come:

- Songs from Suno in place of the first ones.
- Recordings that may lie in a public repository, or better computed ones.
- One round through everything by a human ear, on headphones and on speakers. So far only a machine has listened.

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
