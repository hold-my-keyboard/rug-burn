# sounds: the recorded sound library

Files: `assets/audio/` (not in the public repository, see below), `tools/audio/` and `crates/sound_files/`. The mixer
has its own page, [audio.md](audio.md).

## Use it

`sound_files::Library::load(asset_gen::assets_dir().join("audio"))`, then `library.get("weapon/cannon_shot")` gives a
`Sound` (group, loop, suggested level, takes) and `library.decode(&take)` its samples. A name that is not there has no
recording: play a synthesised sound instead.

* Names are `folder/thing`, all of them in `tools/audio/catalog/*.py`. Vehicles by `Shell::slug()`:
  `engine/big_gulch/idle`. Announcer lines by occasion: `voice/first_blood`, with the words in `text`.
* 48 kHz. Mono for everything with a place in the world, stereo for rooms and music.
* Every group has one loudness (table in `tools/audio/cut.py`). Loops, speech, rooms and music keep it within 2 dB; short
  hits stay up to 14 dB below because their peaks are at the limit already, so the mixer levels every file by its own
  meter. `level` in the manifest says how much louder or quieter a sound is meant to be; files are not turned down for it.
* `hz` of an engine loop: the note that rises with the motor speed. Play it at `wanted / hz`. The four loops of a motor
  count the same thing, high is 3 to 8 times idle. `tools/audio/revs.py OUT.png` draws every motor from idle to the top,
  blended like in the mixer: all lines must rise.
* `music/match_calm`, `match_hot` and `last_minute` share tempo, bar lines and chords: start them at the same position
  (modulo their length) and fade between them at any moment.

## Licence

Everything here was made with ElevenLabs. The manifest says for every file: maker, model, date and generation id. The
files may be shipped inside the game, never offered on their own. So a release packs them into one file, and **the
folder is not in the public repository**: the game then plays the sounds it computes itself. Music is instrumental and
lies in `music/`. The game must run without that folder as well: `tools/game release --no-music` makes a pack without the
group `Music`, and the mixer plays its own tunes. The terms for everybody who gets the game are in
[LICENCES.md](../../LICENCES.md).

## How it is made

Takes are chosen by measurement and by looking at pictures, not by ear.

1. `tools/audio/catalog/` says what every sound is called, what to ask for and how to cut it (options: top of `cut.py`).
2. `tools/audio/wanted.py` prints the prompts that still need takes. They run as lists in one flow of the connector (at
   most 20 per list, or the reply has no links for the rest).
3. `tools/audio/fetch.py REPLY.json` downloads the takes to `captures/sounds_raw/` (not in git).
4. `tools/audio/build.py [NAME_PART]` cuts all takes, ranks them by their faults, writes the best ones and the manifest.
   Takes named in the catalogue win, rejected ones never appear.
5. `tools/audio/sheet.py OUT.png done NAME_PART` draws them; `cargo test -p sound_files` decodes and checks every file
   (length, peaks, offset, tails, loop seams). Without recordings it has nothing to check and passes.
6. `tools/audio/heard.py MATCH.wav` finds the recordings in the sound of a match (`rug_burn --mute --sound MATCH.wav`).
7. `tools/audio/film.py IN.mp4 OUT.mp4` lays one unbroken tune under a cut film: it finds the start signal by itself, lets
   the band come in on it, ends on a last chord and gives way to blasts. The picture is copied, the sound of the game
   stays where it was. The licence was only checked for music in the game: read it again before a film is published.

* Loops: the steadiest part of a take, level evened out, cut between two places that sound alike and blended into each
  other. Patchy or swelling grounds are laid out of pieces of their full parts (`texture`). In loops that one drives on for
  minutes no single tick may stand out (`calm`), or the ear learns the loop.
* The meter hardly counts deep notes, so a bare bass tone gets turned up until it booms: `build.py` says "only deep bass or
  hiss" when less than 5 % of a file lies between 130 Hz and 9 kHz. On purpose only for `explosion/sub`.
* Beeps come back at 4 kHz whatever is asked for: `speed` brings them down to 2 to 3 kHz.
* Engines get the wobble of their note removed and are cut at a whole number of firings. The generator has no idea of
  revs ("full speed" may come back lower than "low speed"), so for most motors the note an ear hears in the take is
  given by hand (`own`) and the take is played up to twice as fast, with most of its colour put back (`_same_body`).
* Most motors hold their note for one to three seconds only, and a loop of that length is a rhythm. `_longer` lays about
  five seconds out of pieces from all over the stretch, each slid until its wave lies on the end of the one before.
* Too few good takes: first takes of a similar sound at another speed (`borrow`: explosions from bigger and smaller ones,
  nails from crashes), then two different takes played as one event (`layers.py`, `a~0.94 + b~1.08` in the generation id).
  Things with a clear tone would beat against each other: those are the good ones again, 12 to 26 % slower or faster.
* Blasts that keep their level for a second run into each other: a race of 52 s had 99 big ones and was one wall of noise.
  `fall` holds a one-shot under a falling line. `explosion/large` and `wreck/big` now have 7 % of their energy left after
  half a second, before it was 25 %. The game levels short sounds by their loudest eighth of a second, so they hit as hard
  as before. What `add` lays over a take falls with it. The same option lets the start of a motor give way to its loop.
* The game has 18 voices for one-shots. Hits and shots end 46 dB under their top (`TAIL`): a nail in plastic held its
  voice for 1.3 s and was heard for 0.2 s. A mine beeps every 0.4 s and a seeker every 0.07 s, so those are cut short.
* `add` lays finished cuts of other sounds over a take (the blow under `wreck/crush`, the arc in `weapon/emp_pulse`),
  `rain` drops single small hits (`explosion/debris`). Whoever changes the recipe of a part builds these again, too.
* A take that rattles gives several hits (`single`). Knocks less than 0.11 s apart stay together (`JOIN`): cut between
  them, a light hit is a tick of 20 ms.
* Starts, stops and endings that came back without a motor or a flame in them are the loop itself, played through a
  curve of speeds (`spin`). Thimble's clockwork is laid out of single ticks (`clockwork.py`).
* Music is cut on bar lines by counting: the generator keeps the tempo it is asked for exactly. The last minute is the
  hot tune under a second take of snare, claps and woodblock.
* The announcer speaks 13 passages; `speech.py` cuts them into lines by the times of the words and adds the megaphone.
* `vorbis.py` calls the reference encoder because ffmpeg's changes the length of a file by up to 128 samples, which is a
  click in a loop.
