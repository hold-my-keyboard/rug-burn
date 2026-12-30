# audio: everything you hear

Code: `game_client/src/audio` and the crate `sound_gen`. The recordings have a page of their own, [sounds.md](sounds.md).

## How it works

| Where | What it does |
| :-- | :-- |
| `sound_gen::live` | Continuous sounds: engines, tyres on floors, tank tracks, torch, fire, wind, hums. From recordings where there are some, computed where there are none. `climb.rs` finds a motor's note on recordings of it going up and down, `climbing.rs` adds throttle, bass, turbo and pops |
| `sound_gen::bank` | Short sounds: one table row per `Sfx` with level, reach, priority and the recipe for a missing recording. `band` plays the music that is not recorded |
| `assets/songs/` | The songs of the title screen and the garage ([more](sounds.md#the-songs)) |
| `sound_gen::mix` | Mixer: voices, ears, room reverb; `tone.rs`, the desk: loudness and filters of every group; `duck.rs`: who makes room for whom; `glue.rs`: one compressor over everything; limiter. The same code plays live and writes files |
| `vehicles/motor.rs` | Revs, load and gear as one hears and sees them: sound, dial and exhaust flames all ask here |
| `audio/library.rs`, `bank.rs` | Read the recordings through `sound_files::Library::open`, make the rest, in the background at the start |
| `audio/ears.rs` | Where a sound is: loudness, left and right, muffling, Doppler |
| `audio/stage.rs`, `stage/places.rs` | Chooses what is heard. `hold` a sound that goes on every frame, `play` one that happens; who gets a voice |
| `audio/alarm.rs` | How loud a warning may still be. Everything that beeps asks here first |
| `audio/cars.rs`, `changes.rs`, `arms.rs`, `conditions.rs` | Engines and tyres; gears, boost, fork, splashes; weapons, turrets, forks and the claw's cable as machines; fire, steam, shields, wind |
| `audio/cues.rs`, `hits.rs` | Every `FxCue`; what two materials sound like when they meet |
| `audio/flight.rs`, `props.rs`, `world.rs`, `rooms.rs` | Shells, sentries, zone; toys that knock and roll; fan, clock, garden, house; echo of the place |
| `audio/announcer.rs`, `commentator.rs`, `music.rs`, `screen.rs` | Match signals; one voice with a queue; songs by screen, mode and excitement; clicks of the interface kit and the workbench |
| `audio/output.rs` | To the sound card through `bevy_kira_audio`, or into a file |

A release carries `assets/audio.pack` instead of the folder: `tools/game pack-audio` makes it, `Library::open` reads either.

## Decisions

* The mixer is one Kira effect. Kira opens the device and calls it; it plays nothing itself. So there is one
  place that decides about voices, and a recording is exactly what a player hears.
* Recordings win by name. They are measured at load with the same meter as the synthesised sounds and brought to
  the level in the tables, so the mix does not depend on where a sound comes from. The meter hears like an ear and
  hardly notices deep bass, so what lies below 75 Hz is cut to 18 % of the energy, except in engines and in the big
  blasts, which have a sub-bass sound of their own.
* A sound without a recipe (0 takes in the table) is only heard when it was recorded.
* Recorded engines are recordings of a motor that climbs, with the note it has at every moment (`engine/*/tape`). The
  reading head runs along with a climb as long as that fits, rests on a held note while the car cruises, and jumps wave on
  wave to a better place when the tape would have to run more than a few percent faster or slower. Loops played faster and
  slower sounded like a tape. The charge of the rail and the low-health beeps stay synthetic, because they follow a value.
* The gearbox one hears is not the one that drives. The simulation has up to six gears for a top speed a toy reaches in
  three seconds and changes them several times a second in a fight: to the ear a wasp. `Motor` has three long gears, a heavy
  crankshaft and a second between two changes.
* A motor climbs about three semitones less far than its recordings do. Up there even a V8 sounded like a kazoo.
* Recorded friction is a rush of noise, and in a fight cars slide half of the time: that was a gate of steam. So a slide
  begins later and lets go slower, loses half its loudness while it lasts, and rubber sings in it (a resonance that climbs
  with the slip, `rolling.rs`). On wood the player's tyres bark once when they let go (`changes.rs`).
* Every synthesised engine is measured at 21 points of rpm and load and corrected to the same loudness curve.
* Eight groups: the player's own motor and tyres, the player's own weapons, hits and machines (`Mine`), the other cars, all
  other effects, the room, music, interface, announcer. What the player does comes first: it pushes the rest down for a
  moment. Effects and other cars are pressed when many of them sound at once.
* Motors, blasts and guitars all want the range between 200 and 3,000 Hz. Each gives something up there (`tone.rs`), so the
  music can be loud without anybody shouting over it. That made the largest difference of all changes: whole fights played
  through the old desk got 4 of 10 from the listener, through this one 7.
* Sound travels 536 units/s here, not 343 m/s to scale: Doppler of a passing toy is about as strong as that of a
  real car passing.
* Nothing is stored that must be cleaned up: a held sound nobody asks for in a frame fades out.
* Continuous sounds: at most 21 of cars, weapons and things and 5 of the room, so a fight at the window does not silence
  the garden, and at most 4 of the same texture. What plays has 6 dB of advantage over what wants its place, or the last
  two in the queue switch each other on and off. Quieter than -56 dB nothing gets a voice. With 18 short sounds, music and
  commentator that makes about 48; the pool has 64 for what is fading out, and that is cut first.
* A warning is news for three seconds: full loudness for one, 12 dB less at the end, then silence until the danger has
  been gone for six. `Alarm` is for dangers that last (little health, a sentry, the wrong way), `Nags` for events that
  repeat (lock, seeker, mine, points in the zone). A new target, another mine and every missile are news of their own.
* Three blasts at a time are at full loudness, the next ones 4, 6 and 8 dB softer. A blast counts for 0.7 s, and only if
  it is not much quieter than the new one: what happens at the other end of the room is no reason to turn down what goes
  off next to the player. The bass under a blast does not count and is as soft as its blast.
* The furniture in front of a sound is looked up before it gets a voice, and remembered for 1.5 s while it does not
  play. Before that, cars behind the wardrobe came and went in every frame: 4556 starts in a match of 53 s.
* The menu has no sound of a room. The garden is noise above 2 kHz, 6 to 12 dB louder there than the title song, and people took
  it for static. The garage keeps it.
* In the menus and at the workbench the music is 5 to 7 dB softer than in a match, and a button that is pressed pushes it
  down by up to 3 dB more: at full loudness it buried every click by 12 dB and more. While the game loads the band plays
  behind the closed door, which the menu then opens. From screen to screen the door falls shut on the old song and
  the new one begins with its first beat, because two songs of different speed fading into each other are a mess. On the way
  back to the menu the same door falls lower and softer.
* A fitted part is a small scene of three to five sounds (`fitting` in `screen.rs`), and every kind has something no other kind
  has: the body snaps in twice, only wheels get the air wrench, a gun is racked, a gadget hisses, a core wakes up. The thud they
  share is soft. Over the garage songs the two most alike have about half in common now; with one wrench for everything it
  was four fifths.
* Behind the pause menu the room stays at a tenth of its loudness instead of stopping: the match goes on online.
* The commentator says one thing at a time. A line has a weight and gets stale; a heavier one interrupts. After a line the
  voice is silent for a while, seven seconds before small talk, two before something that matters: who never stops talking
  is not listened to.
* Every song has two loops that run in step: the whole band and the bare groove. The music goes from one to the other on a bar
  line, when a fight begins or has been over for a phrase. The computed band knows one tune for all matches, and a third version
  of it for the last minute.
* Recorded music has two songs for every mode. The band never stops where its loop ends: everything there leads up to its first
  bar, and a drum roll into nothing was the fault that listeners named most. In a long fight the groove takes the last eight
  bars of the loop instead, and the band comes back with the first one. A toy piano counts every match in over exactly two bars
  and the band drops on the green light; a drum roll leads into the last minute. Both exist as recordings only.
* What goes on and on settles: a shield, a fire or a rattling wreck is loud for a second and then falls back by 5 to 9 dB.

## Testing

* `--sound captures/x.wav` records the game, also with `--mute`. Nothing is played. With `--fixed-step` it does
  not depend on how fast the computer is, but two runs of one match are only alike for the first 40 seconds or so: compare
  mixes on the `--stems` of one run. At the end the log says how many voices were busy, how loud every group was, which short
  sounds had the most energy and how often continuous ones were started. More than a few starts per second mean that
  something flickers.
* `cargo run -p sound_gen --example lab -- engines|synth|floors|textures|bank|cost` renders and measures the sounds
  alone, with the recordings (`synth`, `bank`: without).
* `output.rs` has a test that plays through Kira's pretended sound card and counts the voices; `stage/tests.rs`
  checks that nothing flickers.
* `--stems` writes one more file for every group next to `--sound x.wav` (`x.own.wav`, `x.mine.wav`, ...), after the desk and
  before the ducking. With them another balance can be tried on the same fight without playing it again.
* `RUST_LOG=rug_burn::audio=debug` writes down every sound that starts, with its distance and whether it is the player's.
  With `trace` there is also a line per frame with gear, revs, load and slip of the player's car;
  `lab -- drive FILE` plays all motors and tyres on them.
* Pictures: `ffmpeg -i x.wav -lavfi showspectrumpic=s=1600x700 x.png`.
* The balance was chosen by a listener, not by meters: whole fights with the recordings, through different desks, blind and in
  random order, judged by Gemini ([the record](listening.md)). A match has about -13 LUFS.
