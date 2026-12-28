# To do

What is known to be wrong or missing, with the numbers and the place in the code. Coordinates are world units
(centimetres of the real room, x y z).

## Known faults

These have a test: `#[ignore]` with a pointer to this page, or a ceiling (`TOLERATED`) that may only go down.

- [ ] **A car that nobody steers climbs the rail of a tight curve.** Big Gulch and Slabside fall off there. Seven others go up
      to 4 units high, tip onto their side and come down on the track again. With a driver all twelve stay on, also at full
      throttle.
      Test: `rails_hold_a_car_whose_driver_lets_go` in `crates/asset_gen/tests/track_drive.rs`.
      Idea: an invisible guide above the rails with a collision layer of its own (`crates/core_sim/src/layers.rs`) that only
      the hulls of cars meet. Shots, wheels and the camera must not notice it.
- [ ] **Spots where a dropped car stays stuck**: 45 of 10,221 (3,407 spots, three cars), the goal is 40. All twelve cars:
      228 of 40,884.
      Test: `no_place_is_a_trap` in `crates/arena_bedroom/tests/drops.rs`, with `GAME_SHELLS=all` for all twelve.
      Pits that a car drives into are not among them: `--test pockets` looks for those and finds none.

## Driving and rules

- [ ] **Is the new driving fun?** Measurements, bots and a simulated person with a keyboard say it is calm and easy to steer
      ([numbers](docs/notes/dynamics.md)). The rest only people who play can tell. The sliders in Settings, Driving are there
      to find better numbers; those belong into `vehicle/handling.rs` and `shells.rs`.
- [ ] Cars fall off the course in races: with twelve bots about once each, with eight 0.75 times (12 and 16 races). Ridgeback,
      Zipline, Dustmite and Big Gulch fall two or three times among twelve, tanks and trucks seldom. Most often it
      happens around (210, 60, -80), (140, 12, -20) and (170, 48, -10).
      `cargo run --profile play -p bot_ai --example league -- --mode race` counts it.
- [ ] Tanks cannot take a loop. The room has none.
- [ ] Bots of the loader class never use fork and claw. The tools work (`VehicleState::tool`), the bots do not know them.
- [ ] When only bots are still racing, a race closes 14 s after the winner. About two of twelve get home, never more than four
      in 20 races.
- [ ] King of the Dresser in teams is often one-sided: in 6 of 16 matches between bots one team was more than 40 of 120 points
      ahead at the end. A contested zone pays nobody.
- [ ] A stock Big Rig wins only 17 % of its duels against stock tanks. Against all classes together every one wins 44 to 60 %
      ([numbers](docs/notes/combat.md)).
- [ ] The Skiff scrapes along a rail when it comes onto a track from the side: a hovercraft drifts.
- [ ] 90 places where a car hits something it cannot see, mostly less than 2 units before the thing itself, at the headboard of
      the bed up to 3.7 (a car is about 6 long). 26 of them are at the edge of the quilt. List them with
      `cargo run --profile play -p arena_bedroom --example walls`.
- [ ] The rays of the physics library can fail on tiny convex bodies (parry 0.31.1, `point_tetrahedron.rs`). `Space` in
      `crates/core_sim/src/space.rs` catches that and asks again from a hair beside. Take it out when the library is fixed.

## Picture

- [ ] Measure Baseline on an RTX 2080 Ti. The RTX 3090 Ti is measured
      ([table](docs/RENDERING.md#measuring)).
- [ ] Measure the RTX 4090 again, now that every pixel is drawn.
- [ ] DLSS is not wired up; [RENDERING.md](docs/RENDERING.md#dlss) says what it needs. It wants NVIDIA's SDK.
- [ ] Motion blur exists (Settings, Picture) but is off by default and was never judged.
- [ ] A thin aerial on a fast car is a dashed line, and further away it is gone: from 20 to 55 units on, depending on the car,
      it is narrower than a pixel at 1920x1080.
- [ ] Compare light at wall seams and at the thin bed frame with the reference mode, and look for leaks.
- [ ] The simpler levels of wheels and tracks are heavier than planned: they keep 52 to 83, 33 to 57 and 14 to 20 % of the
      triangles instead of 40, 15 and 5. The tracks of a Bulwark have 160,000 up close and 84,000 one level down. The bodies
      are as planned. No level was ever judged at its real distance.
- [ ] The box of a missile lock is drawn over the name tag of the car it is on.
- [ ] The chase camera rises over cars that drive below it, but a rig that is thrown onto it fills the picture with its
      underside for up to a second (`over_cars` in `crates/game_client/src/camera/boom.rs`).
- [ ] The television camera, which only developer builds have (`GAME_TV=1`, for films), sometimes stands inside a block or
      behind a post for a quarter of a second (`crates/game_client/src/camera/tv.rs`).

## Sound

- [ ] The recordings are not in this repository, because their licence does not allow it ([LICENCES.md](LICENCES.md)).
      Replace them with ones that may be published, or make the computed stand-ins better.
- [ ] Nobody has judged the computed sounds by ear, they were only ever measured. Gemini has listened to the recorded ones and
      to whole fights with them ([how](docs/notes/listening.md)). The balance of the groups is in
      `crates/sound_gen/src/mix/tone.rs`, one number per sound in `bank/mod.rs`, computed motors in `live/engines.rs`, recorded
      ones in `live/climbing.rs`.
- [ ] Computed music has one tune for all matches (`bank/band/chase.rs`), and 50 rows of the table in `bank/mod.rs` have no
      computed sound (`none`): the end of a boost, a claw that grabs, a turbo that sneezes. The commentator has no computed
      voice either, so nobody comments on the match.

## Network

- [ ] Try it over the real internet with people. So far: two real games on one computer with an artificial delay of 150 ms
      and 2 % loss, and many automatic tests.
- [ ] Crashes between two people are corrected by up to 5 units at +150 ms, once by 11.6 (three measurements of 30 s), because
      the server sees the other car up to 0.25 s ahead of the picture.
- [ ] Whoever joins a running match and gets the car of a bot takes it out of everybody's sight for a moment.

## Project

- [ ] `tools/game release` was never run to the end with finished textures. With `--no-cache` it works, the Arch package is
      made that way.
- [ ] macOS: Raster makes the graphics chip of an M4 fail (page faults and hangs in the system log, then a black screen). The
      modes with rays run.
- [ ] macOS: no times of the graphics card, so "Hold frame rate" does nothing and F3 counts no triangles. An M4 can only take the
      time at the ends of a pass, and `telemetry/gpu.rs` asks for it between them.
- [ ] Windows: nothing in the game should prevent it, nobody has tried. `tools/game` is a shell script.
- [ ] Automatic checks on GitHub: format, lints and the tests that need no graphics card.
- [ ] 22 files are longer than the 600 lines we allow ourselves, first of all `shells.rs` (901), `tests/combat.rs` (828) in
      `core_sim` and `audio/music.rs` (790) in `game_client`.
