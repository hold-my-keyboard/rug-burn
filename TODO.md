# To do

What is known to be wrong or missing, with the numbers and the place in the code. The larger plan is in
[ROADMAP.md](ROADMAP.md). Coordinates are world units (centimetres of the real room, x y z).

## Known faults

These have a test. Three kinds of marks: `#[ignore]` with a pointer to this page, or a ceiling (`TOLERATED`, `KNOWN`) that
may only go down.

- [ ] **Fast cars fly off tight banked curves.** On a curve with a radius of 32 a Zipline at 95 units/s climbs over the
      outer rail, and so do cars whose driver lets go, and buggies on the spiral. In a race every car falls about five times
      in four minutes.
      Tests: three in `crates/asset_gen/tests/track_drive.rs`.
      Idea: an invisible guide above the rails with a collision layer of its own (`crates/core_sim/src/layers.rs`) that only
      the hulls of cars meet. Shots, wheels and the camera must not notice it.
- [ ] **Cars jam at the hairpin before the drawer road**, around (161, 3, -120). 25 of 114 bots in a race did not get onto
      the ramp; rigs and tanks cannot turn that tightly.
      Test: `every_class_drives_the_race_course` in `crates/bot_ai/tests/scenes.rs`.
      Idea: a wider way in (`Kit::mouth`), and no tower under the first 20 units of the ramp. Its lowest bar at z -108 makes
      a pocket that holds small cars.
- [ ] **Spots where a dropped car stays stuck**: 94 of 10,143, the goal is 40.
      Test: `no_place_is_a_trap` in `crates/arena_bedroom/tests/drops.rs`.
      Worst places in matches: the gap between the bookshelf and the notebook ramp (0, 0, -200), the corner beside the toy
      chest (240, 0, -200), the books on the desk (40, 84, -200). Part of the number is the test's own fault: it also drops
      cars between loose blocks, which would roll away in a match.
- [ ] **The ramps at the chair are too narrow** (5 units, road nodes 76 to 81). Buggies fall off two times out of five, and
      a Dustmite cannot make the drop from the seat to the floor.
      Test: `every_way_can_be_driven` in `crates/arena_bedroom/tests/links.rs`.
- [ ] **A Ridgeback on slicks can wedge itself in** and does not get out within a minute.
      Test: `nobody_gets_lost_in_a_messy_room` in `crates/core_sim/tests/driving.rs`.

## Driving and rules

- [ ] A car on its roof in a corner lies there for up to 12 s. The rules help after 5 s, but the jump of the flip keeps
      starting that clock again (`crates/core_sim/src/modes/rescue.rs`, `vehicle/recover.rs`).
- [ ] Bots of the loader class never use fork and claw. The tools work (`VehicleState::tool`), the bots do not know them.
- [ ] A race with only bots left closes 10 s after the winner, so only one gets home.
- [ ] King of the Dresser in teams is often one-sided, and a contested zone pays nobody.
- [ ] Big Rigs win 65 % of their duels, more than the 60 % they should ([numbers](docs/notes/combat.md)).
- [ ] 84 places where a car hits something it cannot see, most of them millimetres at the edge of the quilt. List them with
      `cargo run --profile play -p arena_bedroom --example walls`.
- [ ] Nobody has driven all twelve cars by hand. Bots and measurements judged them.

## Picture

- [ ] Measure on the cards the tiers are named after: Baseline on an RTX 2080 Ti, Extreme at 7680x2160 on an RTX 4090. So
      far everything was measured on an RTX 3090 Ti ([table](docs/RENDERING.md#measuring)).
- [ ] Find out why one picture in a hundred takes 31 ms in 4K and 42 ms at 7680x2160, when half of them take 15 and 26 ms.
- [ ] DLSS is not wired up; [RENDERING.md](docs/RENDERING.md#dlss) says what it needs. It wants NVIDIA's SDK.
- [ ] Motion blur exists (Settings, Picture) but is off by default and was never judged.
- [ ] A thin aerial on a fast car is a dashed line: it is narrower than a pixel.
- [ ] Compare light at wall seams and at the thin bed frame with the reference mode, and look for leaks.
- [ ] The simpler levels of wheels and bodies are heavier than planned (a Bulwark has 153,000 triangles in its running gear
      alone) and were never judged at their real distance.
- [ ] The marker of the aimed car is drawn over its name tag.
- [ ] The chase camera rises over cars that drive below it, but a rig that is thrown onto it fills the picture with its
      underside for up to a second (`over_cars` in `crates/game_client/src/camera/boom.rs`).
- [ ] The television camera sometimes stands inside a block or behind a post for a quarter of a second
      (`crates/game_client/src/camera/tv.rs`).

## Sound

- [ ] The recordings are not in this repository, because their licence does not allow it ([LICENCES.md](LICENCES.md)).
      Replace them with ones that may be published, or make the computed stand-ins better.
- [ ] Somebody with ears should play it. Gemini has listened to every sound and to whole fights and chosen between versions
      ([how](docs/notes/sounds.md)), but nobody has heard it on real speakers. The balance of the groups is in
      `crates/sound_gen/src/mix/tone.rs`, one number per sound in `bank/mod.rs`, motors in `live/climbing.rs`.
- [ ] Songs from Suno: they go into `tools/audio/catalog/music.py`, two per mode, with their tempo.

## Network

- [ ] Try it over the real internet with people. So far: two real games on one computer with an artificial delay of 150 ms
      and 2 % loss, and many automatic tests.
- [ ] Crashes between two people are corrected by up to 8.7 units at +150 ms, because the server sees the other car up to
      0.25 s ahead of the picture.
- [ ] Whoever joins a running match and gets the car of a bot takes it out of everybody's sight for a moment.

## Project

- [ ] Make and try a first release (`tools/game release`). The script is there and was never run to the end.
- [ ] Windows: nothing in the game should prevent it, nobody has tried. `tools/game` is a shell script.
- [ ] Automatic checks on GitHub: format, lints and the tests that need no graphics card.
- [ ] Some files are longer than the 600 lines we allow ourselves: `geom/poly.rs`, `shatter.rs`, `track/support.rs`.
