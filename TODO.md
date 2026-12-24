# To do

What is known to be wrong or missing, with the numbers and the place in the code. The larger plan is in
[ROADMAP.md](ROADMAP.md). Coordinates are world units (centimetres of the real room, x y z).

## Known faults

These have a test: `#[ignore]` with a pointer to this page, or a ceiling (`TOLERATED`) that may only go down.

- [ ] **A car that nobody steers climbs the rail of a tight curve** and falls off. With a driver all twelve cars stay on,
      also at full throttle; in a race every car falls about once in three matches.
      Test: `rails_hold_a_car_whose_driver_lets_go` in `crates/asset_gen/tests/track_drive.rs`.
      Idea: an invisible guide above the rails with a collision layer of its own (`crates/core_sim/src/layers.rs`) that only
      the hulls of cars meet. Shots, wheels and the camera must not notice it.
- [ ] **Spots where a dropped car stays stuck**: 45 of 10,221, the goal is 40.
      Test: `no_place_is_a_trap` in `crates/arena_bedroom/tests/drops.rs`.
      Part of the number is the test's own fault: it also drops cars between loose blocks, which would roll away in a match.

## Driving and rules

- [ ] **Is the new driving fun?** Measurements, bots and a simulated person with a keyboard say it is calm and easy to steer
      ([numbers](docs/notes/dynamics.md)). The rest only people who play can tell. The sliders in Settings, Driving are there
      to find better numbers; those belong into `vehicle/handling.rs` and `shells.rs`.
- [ ] Tanks cannot take a loop. The room has none.
- [ ] Bots of the loader class never use fork and claw. The tools work (`VehicleState::tool`), the bots do not know them.
- [ ] A race with only bots left closes 14 s after the winner, so only one or two get home.
- [ ] King of the Dresser in teams is often one-sided, and a contested zone pays nobody.
- [ ] A stock Big Rig wins only 17 % of its duels against stock tanks. Against all classes together every one wins 44 to 60 %
      ([numbers](docs/notes/combat.md)).
- [ ] The Skiff scrapes along a rail when it comes onto a track from the side: a hovercraft drifts.
- [ ] 89 places where a car hits something it cannot see, most of them millimetres at the edge of the quilt. List them
      with `cargo run --profile play -p arena_bedroom --example walls`.
- [ ] The rays of the physics library can fail on tiny convex bodies (parry 0.31.1, `point_tetrahedron.rs`). `Space` in
      `crates/core_sim/src/space.rs` catches that and asks again from a hair beside. Take it out when the library is fixed.

## Picture

- [ ] Measure Baseline on an RTX 2080 Ti. The RTX 3090 Ti is measured
      ([table](docs/RENDERING.md#measuring)).
- [ ] Measure the RTX 4090 again, now that every pixel is drawn.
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
- [ ] Somebody with ears should play it. The computed sounds were only ever measured. Gemini has listened to the recorded ones and
      to whole fights with them ([how](docs/notes/listening.md)). The balance of the groups is in
      `crates/sound_gen/src/mix/tone.rs`, one number per sound in `bank/mod.rs`, computed motors in `live/engines.rs`, recorded
      ones in `live/climbing.rs`.
- [ ] Computed music has one tune for all matches (`bank/band/chase.rs`), and 50 rows of the table in `bank/mod.rs` have no
      computed sound (`none`): the end of a boost, a claw that grabs, a turbo that sneezes.

## Network

- [ ] Try it over the real internet with people. So far: two real games on one computer with an artificial delay of 150 ms
      and 2 % loss, and many automatic tests.
- [ ] Crashes between two people are corrected by up to 8.7 units at +150 ms, because the server sees the other car up to
      0.25 s ahead of the picture.
- [ ] Whoever joins a running match and gets the car of a bot takes it out of everybody's sight for a moment.

## Project

- [ ] Make and try a first release (`tools/game release`). With `--no-cache` it works, the Arch package is made that way. The
      part that finishes the textures was never run to the end.
- [ ] Windows: nothing in the game should prevent it, nobody has tried. `tools/game` is a shell script.
- [ ] Automatic checks on GitHub: format, lints and the tests that need no graphics card.
- [ ] Some files are longer than the 600 lines we allow ourselves: `geom/poly.rs`, `shatter.rs`, `track/support.rs`.
