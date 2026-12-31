# sounds: the recorded sound library

Files: `assets/audio/`, `assets/songs/`, `music/`, `tools/audio/` and `crates/sound_files/`. The mixer
has its own page, [audio.md](audio.md).

## Use it

`sound_files::Library::load(asset_gen::assets_dir().join("audio"))`, then `library.get("weapon/cannon_shot")` gives a
`Sound` (group, loop, suggested level, takes) and `library.decode(&take)` its samples. A name that is not there has no
recording and is silent.

* Names are `folder/thing`, all of them in `tools/audio/catalog/*.py`. Vehicles by `Shell::slug()`:
  `engine/big_gulch/idle`. Announcer lines by occasion: `voice/first_blood`, with the words in `text`.
* 48 kHz. Mono for everything with a place in the world, stereo for rooms and music.
* Every group has one loudness (table in `tools/audio/cut.py`). Loops, speech, rooms and music keep it within 2 dB; short
  hits stay up to 14 dB below because their peaks are at the limit already, so the mixer levels every file by its own
  meter. `level` in the manifest says how much louder or quieter a sound is meant to be; files are not turned down for it.
* `engine/*/tape` are recordings of a motor going up and down. `notes` in the manifest is its curve: (second, Hz). The four
  loops `idle`, `low`, `mid`, `high` with one `hz` each are older and the game plays none of them. Starting and stopping are
  files of their own.
* `music/<mode>_hot` and `music/<mode>_calm` are the whole band and the bare groove of one song: same tempo and same bar lines,
  so they may be swapped on any bar. A mode without songs of its own plays `music/match_hot` and `_calm`. A name that ends in `_b`
  is a second song for the same purpose, which takes turns with the first; the songs in this repository have none.

## The effects

`assets/audio/` holds 347 sounds in 918 files: everything of the catalogue but the announcer (`voice/`) and the music. They were
generated on 30 December 2026 by Stable Audio 3 Small SFX, which runs in Faber Studio on our own graphics card and makes about three
takes a second. `tools/audio/` does the rest:

1. Once: `faber workspace init music/faber-workspace`. The takes lie there. Git keeps the projects and scores of that folder and ignores takes and renders.
2. `generate.py [NAME]` asks for takes. The prompts are those of `catalog/` and the ones in `catalog/wishes.py`, which are written
   for this model.
3. `listen.py [NAME]` lets Gemini score them, blind, and writes the winners into `catalog/picks.json`. The first round hears up to
   fourteen takes as they came, the second one the best of them again, plain and with punch. `--report` prints what it heard.
4. `generate.py --thin --takes 14` makes more takes with the best prompts of sounds that have too few good ones, and
   `listen.py --round 3` hears those.
5. `motorshop.py hear`, then `plan`, does the same for the motors, see below.
6. `build.py [NAME]` cuts what won, levels it and writes the files and the manifest. `tools/game test sound_files` checks every file.

What we learned:

* **Say what was recorded, in plain words.** The model learned from titles of recordings. "Heavy cannon shot, sharp crack and deep
  boom, close, dry" gives a cannon. The language of the older prompts, "saturated, tight snapping transient", gives noise more often.
* **Many takes, not long prompts.** Of ten takes of one prompt two or three are very good and some are something else altogether.
* **Give it little time.** One and a half seconds for a short hit: with four it adds a second bang.
* **The resident engine of Faber makes one take after the other** and leaves the card idle. `generate.py` starts several of its own
  with `--headless`: six times as fast.
* **A good sound is not yet a good fight.** The first complete set won every single comparison and lost the whole match, 6 to 7: long
  bodies piled up. `cut.slim` limits the energy of a one-shot (`BODY`), `cut.without_hiss` the hiss of what goes on for minutes
  (`HISS`), and `TONE` in `wishes.py` gives blasts their bass. After that it won 6.7 to 3.3 in a deathmatch and 6.3 to 3.3 as king of
  the dresser; a race is even, 5.0 to 5.3.
* Never let more than a dozen listeners run at once. Each looks up many addresses, and thirty of them made a name server at home
  refuse the whole computer.
* The scores of the listener wander by a point or two from one hearing to the next, and once by five. Nothing was chosen that did
  not do well twice.

The first set, that of version 0.2.0, was computed and is gone. In the same blind comparisons it got 2.4 of 10 on average, the new one 7.7, over 282 sounds. The motors were heard on their own: 1 or 2 before, 7 or 8 now.

### Motors

The game does not play a loop faster and slower. It runs along recordings of a motor that climbs or falls, and has to know the note at
every moment ([climb.rs](../../crates/sound_gen/src/live/climb.rs)). `motorshop.py` gets there without anybody measuring by hand:

* `pulls.line` follows the strongest line of a take, which is what an ear calls the note. A search for the whole comb of overtones
  is more exact and falls for half and double the note.
* A take may hold a change of gear, or run on into another motor. `pulls.slopes` sees how far everything in the sound moves from
  one moment to the next. Where the line moves otherwise, the stretch ends.
* Most takes climb in half a second and fall for three. A motor played backwards is one that climbs: its lines are the same both ways,
  and no listener has noticed.
* `plan` takes stretches until every note of the motor is there several times, upwards and downwards, and prints the `span` for
  [climbing.rs](../../crates/sound_gen/src/live/climbing.rs).
* The clockwork of Thimble has no note. `clockwork.py` lays single ticks of one take over the whir of another one.

`cargo run --release -p sound_gen --example lab -- engines NAME` plays the result the way the game does.

## The songs

`assets/songs/` is a second library with a manifest of the same form: `music/menu`, one `music/garage_<class>` for each of the six
classes, and the music of the matches: `music/match_hot` and `music/match_calm` for all four ways to play, `music/last_minute`, and
played once, `music/countdown`, `music/drum_roll`, `music/victory`, `music/defeat` and `music/draw`. A recording of the same name in `assets/audio/` wins over it. In a release the folder lies open beside the others, and
`--no-music` does not touch it.

The songs are projects of Faber Studio: `music/title_song.composition.json`, `music/garage/` and `music/match/`. Faber exports a loop without a seam
(`seamless_loop`) and writes a `.timeline.json` beside it, with bars, sections and cues. The garage follows that file
([garage.md](garage.md)), so export both together. The title song is older and has none; `client_menus/src/tour.rs` counts its 96 bars. Its loop
was made by printing it twice in a row and cutting out the second pass. Whatever writes the file has to keep its exact length, as
`tools/audio/vorbis.py` does, for the reason named at the end of this page. `music/title_theme`, `_ii` and `_iii` are earlier
title songs; Git keeps their projects, not their renders.

The match song is 48 bars at 138 beats a minute in E minor, six parts of eight: riff, horns, tune, stomp, break, climb. One hook runs
through all of it. The last minute is the same song at 154, a tone higher. The count-in runs at 120, so that three, two and one fall
on a beat each, and is four seconds long; the game leaves out the first half second. The files were mixed from the single tracks of
the projects, because Faber cuts off what still rings at the end of a loop (`seamless_loop`), which clicks: every track got its
last note carried over the seam. Things that listeners named again and again: recorded horns sound fake as soon as they carry a tune
alone, so a guitar plays with them; two loud guitars need a tune that stays out of their way; and the drums come from one microphone
per track, which lets the room be loud and the cymbals soft.

## Licence

**Everything in `assets/audio/` and `assets/songs/` is public.** A test in `crates/sound_files` lets only sounds in that were made in
Faber Studio ([LICENCES.md](../../LICENCES.md)). What a model on our own computer makes belongs to us, unlike the files of a service.

The set of the film was made with ElevenLabs, except five songs from Suno. Those files may be shipped inside a game, never offered on their own, so they are not in the repository. Keep
such a set in a folder outside of it: `GAME_AUDIO=FOLDER tools/game release` builds a game with it, packed into one file. Whoever makes
a set of their own is bound by the terms of the service that made it, so read them before you pass anything on.

The game runs without recordings as well, in silence. `--no-music` makes a pack without the group `Music`.

## How the set of the film was made

With `SOUND_SET=film` the catalogue is the one of that set. The tools write to `assets/audio/` all the same: move what they made out
of the repository before you commit.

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
5. `tools/audio/sheet.py OUT.png done NAME_PART` draws them; `tools/game test sound_files` decodes and checks every file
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
