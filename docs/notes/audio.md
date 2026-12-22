# audio: everything you hear

Code: `game_client/src/audio` and the crate `sound_gen`. The recordings have a page of their own, [sounds.md](sounds.md).

## How it works

| Where | What it does |
| :-- | :-- |
| `sound_gen::live` | Continuous sounds: engines, tyres on floors, tank tracks, torch, fire, wind, hums. From recorded loops where there are some, computed where there are none |
| `sound_gen::bank` | Short sounds: one table row per `Sfx` with level, reach, priority and the recipe for a missing recording. `band.rs` plays the music that is not recorded |
| `sound_gen::mix` | Mixer: voices, ears, room reverb, ducking, limiter. The same code plays live and writes files |
| `audio/library.rs`, `bank.rs` | Read the recordings through `sound_files::Library::open`, make the rest, in the background at the start |
| `audio/ears.rs` | Where a sound is: loudness, left and right, muffling, Doppler |
| `audio/stage.rs`, `stage/places.rs` | Chooses what is heard. `hold` a sound that goes on every frame, `play` one that happens; who gets a voice |
| `audio/alarm.rs` | How loud a warning may still be. Everything that beeps asks here first |
| `audio/cars.rs`, `changes.rs`, `arms.rs`, `conditions.rs` | Engines and tyres; gears, boost, fork, splashes; weapons, turrets, forks and the claw's cable as machines; fire, steam, shields, wind |
| `audio/cues.rs`, `hits.rs` | Every `FxCue`; what two materials sound like when they meet |
| `audio/flight.rs`, `props.rs`, `world.rs`, `rooms.rs` | Shells, sentries, zone; toys that knock and roll; fan, clock, garden, house; echo of the place |
| `audio/announcer.rs`, `commentator.rs`, `music.rs`, `screen.rs` | Match signals; one voice with a queue; tunes by screen and excitement; clicks of the interface kit and the workbench |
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
* Recorded engines: the two loops around the wanted pitch are blended and played at that pitch; load is a filter
  and an overdrive on top. The synthesised engine runs 8 dB below for pops, misfires, turbo and blower. The
  charge of the rail and the low-health beeps stay synthetic, because they follow a value.
* Every synthesised engine is measured at 21 points of rpm and load and corrected to the same loudness curve.
* Loudness: 6 dB of headroom before the limiter. Effects and other cars are pressed when many of them sound at
  once, so the player's own car stays clear.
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
* Behind the pause menu the room stays at a tenth of its loudness instead of stopping: the match goes on online.
* The commentator says one thing at a time. A line has a weight and gets stale; a heavier one interrupts.

## Testing

* `--sound captures/x.wav` records the game, also with `--mute`. Nothing is played. With `--fixed-step` the file is
  the same on every run. At the end the log says how many voices were busy, how loud every group was, which short
  sounds had the most energy and how often continuous ones were started. More than a few starts per second mean that
  something flickers.
* `cargo run -p sound_gen --example lab -- engines|synth|floors|textures|bank|cost` renders and measures the sounds
  alone, with the recordings (`synth`, `bank`: without).
* `output.rs` has a test that plays through Kira's pretended sound card and counts the voices; `stage/tests.rs`
  checks that nothing flickers.
* Pictures: `ffmpeg -i x.wav -lavfi showspectrumpic=s=1600x700 x.png`.
* The levels were set by measurement and by pictures, not by ear: about -17.5 LUFS for a whole match, peaks below -1 dB.
