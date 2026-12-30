# sounds: the recorded sound library

Files: `assets/audio/`, `assets/songs/`, `music/`, `tools/audio/` and `crates/sound_files/`. The mixer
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
* `engine/*/tape` are recordings of a motor going up and down. `notes` in the manifest is its curve: (second, Hz). The four
  loops `idle`, `low`, `mid`, `high` with one `hz` each are older; menus and start and stop still use them.
* `music/<mode>_hot` and `music/<mode>_calm` are the whole band and the bare groove of one song: same tempo and same bar lines,
  so they may be swapped on any bar. `_b` is the second song of a mode, menu and garage have two as well.

## The effects

`assets/audio/` holds 342 sounds in 775 takes, made in Faber Studio. Everything of the catalogue is there but the announcer
(`voice/`) and the music.

`tools/audio/faber_recipes/` has a recipe for each one, and `tools/audio/faber_sfx.py` lets Faber make them, checks them the way the
game does and writes the manifest:

1. Once: `faber workspace init music/faber-workspace`. Faber works there, and Git ignores that folder.
2. `tools/audio/faber_sfx.py --all` makes the whole set. After that `--only weapon/cannon` or `--group Engine` makes a part of it.
3. `tools/audio/faber_sfx.py --manifest-only` writes the manifest after a part was made. It needs the exports of all sounds in the
   workspace, so step 2 comes first in a fresh copy of the repository.
4. `cargo test -p sound_files` decodes and checks every file.

## The songs

`assets/songs/` is a second library with a manifest of the same form: `music/menu` and one `music/garage_<class>` for each of the six
classes. A recording of the same name in `assets/audio/` wins over it. In a release the folder lies open beside the others, and
`--no-music` does not touch it.

The songs are projects of Faber Studio: `music/title_song.composition.json` and `music/garage/`. Faber exports a loop without a seam
(`seamless_loop`) and writes a `.timeline.json` beside it, with bars, sections and cues. The garage follows that file
([garage.md](garage.md)), so export both together. The title song is older and has none; `menus/tour.rs` counts its 96 bars. Its loop
was made by printing it twice in a row and cutting out the second pass. Whatever writes the file has to keep its exact length, as
`tools/audio/vorbis.py` does, for the reason named at the end of this page.

## Licence

**Everything in `assets/audio/` and `assets/songs/` is public.** A test in `crates/sound_files` lets only sounds in that were made in
Faber Studio ([LICENCES.md](../../LICENCES.md)).

The set of the film was made with ElevenLabs, except five songs from Suno and the toy piano that counts a match in, which
`countin.py` computes. Those files may be shipped inside a game, never offered on their own, so they are not in the repository. Keep
such a set in a folder outside of it: `GAME_AUDIO=FOLDER tools/game release` builds a game with it, packed into one file. Whoever makes
a set of their own is bound by the terms of the service that made it, so read them before you pass anything on.

The game runs without recordings as well: it then plays what it computes. `--no-music` makes a pack without the group `Music`.

## How the set of the film was made

These tools write to `assets/audio/` too. Move what they made out of the repository before you commit.

Takes are chosen by ear. The ears are Gemini's: Claude cannot hear. Every candidate for a sound is put into one clip, blind,
in random order and at the same loudness, and the listener is told what the sound is for and that it is heard inside a loud
mix, again and again. The first set of sounds was chosen by measurement and by looking at pictures, and it showed: in the blind
comparisons it got 3.1 of 10 on average, the best new takes 7.4. [The full record](listening.md) says what was asked and how far to
trust the answers.

1. `tools/audio/catalog/` says what every sound is called, what to ask for and how to cut it (options: top of `cut.py`).
2. `tools/audio/wanted.py` prints the prompts that still need takes. They run as lists in one flow of the connector (at
   most 20 per list, or the reply has no links for the rest).
3. `tools/audio/fetch.py REPLY.json` downloads the takes to `captures/sounds_raw/` (not in git). Songs from Suno lie in its
   folder `suno`: `<id>.wav`, `songs.json` with the words they were made from, and `stems/<id>/<instrument>.wav`.
4. `tools/audio/build.py [NAME_PART]` cuts all takes, ranks them by their faults, writes the best ones and the manifest.
   Takes named in the catalogue win, rejected ones never appear.
5. `tools/audio/sheet.py OUT.png done NAME_PART` draws them; `cargo test -p sound_files` decodes and checks every file
   (length, peaks, offset, tails, loop seams).
6. `tools/audio/heard.py MATCH.wav` finds the recordings in the sound of a match (`rug_burn --mute --sound MATCH.wav`).
7. `tools/audio/film.py IN.mp4 OUT.mp4` lays one unbroken tune under a cut film: it finds the start signal by itself, lets
   the band come in on it, ends on a last chord and gives way to blasts. The picture is copied, the sound of the game
   stays where it was. In December 2026 the terms of ElevenLabs Pro and Suno Pro allowed music in a YouTube film that says
   an AI made it: read them again before the next one.

* What to ask for: material and weight, "crunchy, saturated, heavy, low", "single hit" or "constant". "Close-mic, dry", which
  the first set asked for everywhere, gives small and polite sounds.
* `forge.py` gives a cut its punch the way a mixing desk does: a harder attack, body, a little overdrive. The sets
  (`TAP`, `CRASH`, `GUN`, `BLAST`...) are in `catalog/model.py`.
* A loop is judged over its seam, six seconds long. Anything that swells or pulses comes round again and again: `texture=True`
  lays two layers of short pieces over each other instead, `thick` adds a third below them.
* Loops: the steadiest part of a take, level evened out, cut between two places that sound alike and blended into each
  other. Patchy or swelling grounds are laid out of pieces of their full parts (`texture`). In loops that one drives on for
  minutes no single tick may stand out (`calm`), or the ear learns the loop.
* The meter hardly counts deep notes, so a bare bass tone gets turned up until it booms: `build.py` says "only deep bass or
  hiss" when less than 5 % of a file lies between 130 Hz and 9 kHz. On purpose only for `explosion/sub`.
* Beeps come back at 4 kHz whatever is asked for: `speed` brings them down to 2 to 3 kHz.
* Motors for driving are asked for as "accelerating from idle to redline, one long pull"; `pulls.py` follows their note and
  `motors.py` cuts them into tapes with even loudness.
* The older engine loops get the wobble of their note removed and are cut at a whole number of firings. The generator has no idea of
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
* Songs from ElevenLabs are cut on bar lines by counting: it keeps the tempo it is asked for exactly and begins on the first
  beat. The bare groove is a part of the same song where the guitars rest. The drum roll before the last minute comes from the
  song of the last minute.
* Suno takes the tempo as a suggestion (144 where 140 was asked for) and changes it by up to 1 % on the way, so its bar lines
  are measured and the catalogue says where a stretch begins in seconds, and how fast it is there. All of them are then played
  at one tempo.
* How long a loop should be, by blind comparison: 24 to 36 bars with a riff, a run-up and a drop got 7 or 8 of 10. Sixteen bars
  of nothing but the loudest part got 5, and so did 40 bars and more, because then weaker parts get in. It begins with its
  strongest bar, the one the players hear on the green light, and ends with the run-up to it.
* The bare groove of a song from Suno is made of its own instruments: Suno splits a song into twelve (`band`). They lie
  exactly on the song, but above 1 kHz they are made anew. So they can play alone, and cannot be used to take something out of
  the song by subtracting it. They are taken from the quiet bars: in the loud ones the bass plays the riff, and drums and
  bass alone are as wild as the whole band. One song has no quiet bars, so the groove of another one in E minor rests there.
  The `vocals` file also shows where somebody shouts, which a listener overhears two times out of three.
* Songs are judged three times: whole, then half a minute of each against the others at the same loudness, with the question
  whether it is still good after ten minutes, and then the way a match plays them, the band, the groove and the band again.
  Four songs were replaced after the second round, and one from Suno lost the third until its bars with shouts were gone. What is
  exciting once wears out first: scratches that hammer, a siren, a lead guitar that never rests. Bars with shouts in them
  are left out, because the announcer talks over them.
* The announcer has 139 lines in several takes each. `speech.py` cuts them by the times of the words, takes out gasps, and
  sends them through the loudspeakers of an arena.
* `vorbis.py` calls the reference encoder because ffmpeg's changes the length of a file by up to 128 samples, which is a
  click in a loop.
