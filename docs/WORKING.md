# Working on this repository

For whoever opens it next, a person or an assistant. What the game is and how to play it is in the
[README](../README.md).

## The way of working here

* **All edits first, then one build and one test.** Think a change through to its end, read the code again like a
  compiler, then build once.
* **Somebody may be using this computer.** Build and test through `tools/game`, which takes half of the cores and leaves the
  other half alone. An assistant opens no window, makes no sound and stops only processes it started.
* **With two graphics cards, leave the strong one to the person.** Tests, pictures and Blender take the card named by
  `GAME_GPU`, for example from a file `.dev-env` with the line `GAME_GPU="3090 Ti"`. Without it the game takes the
  strongest card.
* Look at what you made. A picture costs a minute: `tools/game shot out.png --scene match --mode race`.
* No real brands, logos or characters, also none that only look like them. No stubs. Tests are not made easier to
  pass: a known fault gets `#[ignore = "known fault: ..."]` or a ceiling that may only go down, and a line in
  [TODO.md](../TODO.md).
* The rest of the rules for the code is at the end of [ARCHITECTURE.md](ARCHITECTURE.md).

## Commands

`tools/game help` lists all of them. They work from any folder; names of files count from this one, the workspace.

| To | |
| :-- | :-- |
| check types, format and lints | `tools/game check` |
| test after a change, without a window or a graphics card | `tools/game test`: the small tests, a few seconds |
| run every test, before a release or a push | `tools/game test --all`: about a minute |
| run one test | `tools/game test core_sim flight::`: a crate and a part of its name |
| play | `tools/game play [game options]` |
| get a picture without a window | `tools/game shot out.png [game options]` |
| measure | `tools/game bench out.json [game options]` |
| use the real game with menus and keys where nobody sees it | `tools/game hidden [game options]` |
| play over the network against yourself | `tools/game online captures/online` |
| build a model again and see it | `tools/game model vehicles/brickhouse --preview`, pictures in `captures/models/` |
| see a model in the game's light | `tools/game shot out.png --scene viewer --model vehicles/brickhouse.glb` |
| make sound effects again in Faber Studio ([how](notes/sounds.md)) | `tools/audio/generate.py NAME`, `tools/audio/listen.py NAME`, `tools/audio/build.py NAME`, then `tools/game test sound_files` |
| let bots fight or race each other, much faster than in reality | `cargo run --profile play -p bot_ai --example league -- --mode race --seeds 4` |
| find invisible walls, and visible things a car drives through | `cargo run --profile play -p arena_bedroom --example walls` |
| make a release | `tools/game release` |
| install the game on Arch Linux, to try it out | `tools/game install` |
| install it as others get it | `tools/game install --full` |

Game options, remote control and films: [PLAYTESTING.md](PLAYTESTING.md).

## How it builds

* **Half of the cores, whatever computer it is.** `half` in [tools/cores.sh](../tools/cores.sh) shows a command only that many, so
  compilers, linkers and tests all keep to it.
* **Quick builds** are for this computer alone: tests, `tools/game play`, pictures and `tools/game install`. They use a preview
  compiler, which reads the code on many cores at once, Cranelift instead of LLVM for our own code in tests, and the linker mold
  ([tools/quick.toml](../tools/quick.toml)). Where one of these is not installed they are ordinary builds. To install them on Arch:
  `sudo pacman -S --needed clang mold`, and `rustup toolchain install` with the name in `tools/cores.sh`, `--profile minimal` and the
  components `clippy rustfmt rust-src rustc-codegen-cranelift-preview`.
* **What others get** is built by the compiler in `rust-toolchain.toml`, without any of this: `tools/game release`.
* **The client is ten crates**, not one. A change in the HUD compiles the HUD and links the game. So whatever two screens share goes
  into `client_base` or `client_ui`, and a screen never uses another one.
* **Every crate has one test program**, `tests/all/`: linking the engine takes longer than most tests. `cargo-nextest` runs them side
  by side, each one alone in a program run of its own, so a test cannot leave anything behind for the next.
* **The tests have two levels** ([.config/nextest.toml](../.config/nextest.toml)). A test that plays, with bots, a room full of cars
  or a server, belongs to the big ones, which only `--all` runs. Building and installing never run a test.

## Where things are

| | |
| :-- | :-- |
| `crates/core_sim` | the rules: driving, weapons, damage, modes. No picture, no sound |
| `crates/bot_ai`, `crates/net_sync` | bots, network and the server without a player |
| `crates/arena_bedroom` | the room: what stands where, roads, hazards |
| `crates/asset_gen` | shapes and textures made in code, loading of models, the cache on disk |
| `crates/render_rt`, `vendor/room_solari` | the picture; ray-traced light |
| `crates/sound_gen`, `crates/sound_files` | the mixer and what bends recordings to the cars; a reader for the files |
| `crates/client_*` | the parts of the client: keys and settings, interface kit, cars, camera, sound, effects, HUD, garage, menus |
| `crates/game_client` | the game itself: puts them together, loads, starts matches |
| `assets/`, `tools/blender`, `tools/audio` | finished models, sounds and songs, and the scripts that make them |
| `docs/notes/` | a page per part: how it works and why. Keep them true when you change something |
| `TODO.md` | what is known to be wrong or missing |
| `CHANGELOG.md` | what has changed since the demo. Whatever a player notices gets a line there |
| `captures/`, `target/` | pictures and builds, not in the repository |

## What has cost hours before

* **`cargo check` knows nothing about shaders.** They are compiled when their mode first runs. After a change to a
  `.wesl` or `.wgsl` file take one picture each with `--rt off`, `--rt hybrid` and `--rt full` and look for `ERROR` in
  the output. A broken shader shows as a black or missing pass, not as a crash.
* **Bevy 0.20 is newer than most of what is written about it.** Do not trust memory or the web: its source lies in
  `~/.cargo/registry/src/*/bevy_*-0.20.1`. The versions in `Cargo.toml` are pinned because they belong together.
* **Textures are made again when their tools change.** A change to one recipe in `asset_gen/src/textures/recipes`
  costs that recipe. A change to anything beside it (`noise`, `maps`, a font) costs all of them, several minutes at
  the next start. Collect such changes. Never delete the cache "to be safe": its keys notice changes by themselves.
* **The first run on a computer needs minutes**, and so does the first one after a change to the texture tools.
  `tools/game shot` waits for that. A script with a time limit of its own should not stop the game before; what is
  finished by then is kept.
* **Screenshots through the remote control need a window**, so use `tools/game hidden`. Runs with `--offscreen` take
  theirs with `--shots`.
* **Scripted runs count frames from the end of loading** and give the same match for the same arguments. Compare
  pictures only with the same `--seed`, size, tier and frame.
* **One measurement per graphics card at a time.** `tools/game bench` waits for its turn; a game or Blender on the same
  card spoils the numbers without a warning.
* **Rules must be the same on every computer**: no `HashMap` order, no clock, no random numbers except `SimRng`,
  `units::TICK` instead of frame time. Otherwise clients of a network game jump, and nothing else tells you.
* **What is not spawned with `visual` or `visual_lods` of `render_rt` does not exist for rays**: no shadow, no
  reflection, and in full ray tracing no picture. Nothing outside `render_rt` makes a material.
* **The files in `assets/models` are built by scripts.** Never change one by hand: the next export throws it away.
  `tools/game inspect FILE.glb` says what the game sees in it; [ART.md](ART.md) says what it expects.
* **The release is a different build**: without the feature `dev`, with only warnings in its log, and with files
  beside the program instead of in the workspace. `tools/game release` tries it out; `cargo check -p game_client
  --no-default-features` is the quick look.
* **Disk space**: `target/` grows to 100 GB and more, `~/.cache/rug-burn` by about 1 GB with every new generation
  of textures. A full disk shows up as strange errors of the linker.
