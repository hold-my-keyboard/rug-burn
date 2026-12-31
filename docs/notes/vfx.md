# vfx: sparks, smoke, debris

## How it works

* `render_rt::particles` draws two layers on the `GameCamera`.
  * **Puffs** (`Particles::puff`): smoke, fire, dust and flakes (fluff, feathers, paper, splinters, shards, glass,
    motes). They cover what is behind them and are lit: every film of smoke stores its light from six sides, so sun, room
    light and nearby lamps all shade it. Drawn at internal resolution after the transparent pass, before the upscaler.
  * **Sparks** (`Particles::spark`): streaks, glows, flashes, jets, rings, beams, glints. They only add light. Drawn at
    output resolution after the upscaler, before the lens, so they stay sharp and feed the bloom.
  * Both layers keep out of the way of the player, in the shaders: streaks are needles that get shorter and thinner near
    the lens (`STREAK_LENGTH`, `STREAK_WIDTH`), glints never cover more than a hundredth of the distance, glows and fire
    lose light when they fill the picture (`CROWDING`), and smoke between the lens and the own car (9 to 17 units) thins
    out (`CLOUDS_CLEAR`).
* A particle is written once, at birth. The shader works out its place from its age (start, speed, drag, lift, floor), so
  the CPU never touches it again. Both layers are rings of fixed size: the oldest particle gives way, nothing can leak.
* `render_rt::marks` tints what lies on the solid world: skids, pressed pile, wet tracks, scorch, chips, soot, splashes.
  A mark is a flat patch in a ring of 16384. The finished picture of the solid things is multiplied with it, after the
  denoiser and before anything see-through; the depth of the picture keeps it from hanging over edges. Works in every
  lighting mode, costs nothing for materials, needs no sorting. `Marks::change` lets a strip grow with its wheel.
* `client_vfx` turns cues and states into effects. `kit::Fx` is the toolbox (a spot with its floor, sun and shade;
  dice, particles, flashes, stains).
  * One-shot cues: `cues` calls the recipes in `weapons`, `impacts`, `blasts`, `world`.
  * Everything that drives: `cars` reads the vehicles once per frame and calls `wheels`, `engine`, `torch`, `harm`,
    `tracks`. `scrapes` watches bodies grind along the world, `shots` follows projectiles.
  * Jumps: `engine` lights four flames under the corners of a car when it jumps, and for as long as the key pushes.
  * A supercharged gun shows like an overcharged one, only four times as busy (`harm`), and its torch flame is longer.
  * Solid things: `debris` (lost parts as physics bodies on the Debris layer, at most 48 together with the chunks),
    `remains` (chunks of broken props), `casings` (144 pooled brass cases that fly by formula), `puddles` (glue and oil as
    meshes, burning oil).
  * `room`: fluff under furniture, wind, booster pads, lamps around the capture zone, and specks of dust in the sun when
    `RenderSettings::volumetrics` is off (the lens draws them otherwise).
  * `cable`: the line of the Skiff's claw, by dynamics.
  * `lights`: a fixed pool of 20 point lights. No flash throws more light at the camera than `MOST` allows, in the dark ten
    times less than in the sun: a blast ten units in front of the lens lights what stands next to it like the sun, and
    does not whiten the room. `Flashes::daylight` follows the place where the player looks (`room::air`).
* A lamp that stands on or right beside a car needs its candela from `kit::to_the_eye`, with one value for the dark and one
  for daylight. With one value for both, the boost burnt the rear of the own car to a white patch under the bed.
* Tyre smoke and rubber need two things at once: a tyre that has let go (`WheelState::slip`) and rubber that really rubs
  over the ground (`wheels::rubbing`, in units/s). `slip` alone is 1 at walking pace and close to its limit at full power.
* Marks of tyres: `tracks` draws strips that ease in and out over a few units, narrower on cloth, never darker than about
  half; `marks.wesl` puts the tread into them (`tread`). All wheels of a belt share the strip of the last one.
* `remains` cuts two ways to break for every `PropKind` with `asset_gen::toys::shatter::remains`, in the background after
  the start. On `FxCue::PropBroken` it takes the place of the nearest prop of that kind whose `Destructible` is used up;
  without one (a network client may not know) the chunks fly from the point that was hit.
* Fire and sparks go along with only 30 percent of the automatic exposure (`STEADY` in `particles/types.wesl`, read from the
  lens' buffer, `ExposureState` in `lens/shaders/base.wesl`): under the bed, where the lens is wide open, a flame keeps its
  shape instead of flooding the picture, and a shot in the sun can still be seen. The quick reflex of the lens to a glare
  (`reflex`) dims them in full, otherwise the fire of a blast would grow brighter exactly when the lens closes against it.
* `kit::Ring` with `fx.ring(..)` is the way to draw rings. A `Spark` of the shape `Ring` without `stretch` has no thickness
  and is invisible. Coloured light stays coloured below about 3000 nits and turns white above.
* The loading screen waits for the films (`particles::films_ready`, the job "Striking a match"), also in developer scenes:
  without that the first seconds of a picture had no smoke.
* Vehicle effects run in `PostUpdate` and only read the simulation, so net replays cannot play them twice.
* The films of smoke and blast are gas simulations made in Blender, the flame is painted with periodic noise:
  `tools/game model vfx/flipbooks [puff|blast|flame] [grid] [again]`.

## Look at it

* `tools/game shot out.png --scene viewer --model vfx --fixed-step` plays every cue in a grid, `vfx:cars` vehicles in
  trouble, `vfx:cannon` a single act (names in `client_vfx/src/demo/acts.rs` and `client_vfx/src/demo/puppets.rs`). An act repeats every 120
  frames, so a frame number is always the same moment.
* `vfx:blast-near` (tick 30 of its loop) is a wreck between the lens and the stage. `vfx:boost-dark` and `vfx:blast-dark`
  play under a roof: that is where light effects go wrong first. They are not part of the grid.

## Decisions

* No `bevy_hanabi`: its particles are neither lit nor sorted nor soft where they meet a surface, and they cannot be drawn
  at two resolutions. The renderer here is one storage buffer and two draw calls.
* No decals in the G-buffer: that would tie marks to every material and every lighting mode. Multiplying the lit picture
  is the same as a darker surface colour, except that a mark also dims reflections, which rubber and soot do.
* Lights are pooled entities that never go away, because the ray-traced lighting remembers lights by entity.
* Casings and particles are not in the ray-traced scene; debris, puddles and zone lamps are.
* Chunks ask for their materials when something breaks and not at the start, so that they take no video memory for nothing.
