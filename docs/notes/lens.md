# lens: camera look, sunbeams, dust

Files: `render_rt/src/lens` and `render_rt/src/volumetrics`.

## Contract for others

* `ScreenFx` (in the prelude) sits on the `GameCamera` by itself. The client raises `emp`, `damage`,
  `boost`, `flash` (0 to 1) when something happens and calls `ScreenFx::decay(dt)` every frame. All four
  belong to the edges of the picture: around the own car there is a tenth of the static of `emp`, a
  twentieth of `flash` and nothing of the other two.
* `LensFocus` is the camera rig's input: `distance` to the sharp plane on the view axis, `range` that stays
  sharp in front of and behind it, `strength` (0.55 in a match for who wants it soft, else 0; 1 in the garage;
  the menus set it shot by shot), `tilt` of the lens in radians. With 0.3 the floor and the cars on it keep a
  quarter of their blur and stay readable far ahead, everything that stands up melts away. Use 0 for
  photographs.
* `KeepSharp { radius }` on an entity: blur is held down in a soft sphere around it (nearest 16). For cars,
  with half their length as `radius`; the sphere is 1.7 times bigger, so a trailer is in it too.
* The lens owns exposure, glow, tone curve, grading: `Tonemapping::None` is set on the `GameCamera` by the
  lens. Light the scene in real units and leave the brightness of the picture to it. What is brighter than 2
  after exposure glows (sunlit paper ends up near 1.4).
* `Studio { ev, glow, haze }` on the `GameCamera` sets the exposure by hand and takes a share of the glow and
  of the light in the air: for the garage, whose light never changes.
* Sunbeams come by themselves from the sun (the first `DirectionalLight`) and the window (`SkyPortal`):
  whatever hangs in the window cuts into them, by rays or, in the raster mode, by the sun's shadow maps. Every
  spot and point light draws a cone or a halo where there is dust.
* `volumetrics::HazeFrom(place)` on a lamp, in the space of the lamp: its light shows in the air from there.
  For headlights, whose light stands above the glass so that it reaches the floor.
* `DustVolume { half_size, density }` with a `Transform` marks a dusty place; density is added to the 1 of the
  room. `arena_bedroom/src/dust.rs` puts one under the bed and one into the closet.
* Order in the `Core3d` schedule: `MainPass` has denoiser, marks, `AirSystems` (light in the air), the
  upscaler's copy of the opaque picture, transparent things, soft particles, and then what those covered of
  the light in front of them. The lens runs in `Core3dSystems::PostProcess` (output resolution).
* The light in the air uses the alpha channel of the picture between its two passes: it is 0 before anything
  transparent is drawn, so whatever draws there has to write its coverage to alpha, as every usual blend
  state does.

## How it works

`lens/node.rs` runs the kernels in `lens/shaders/`: half resolution copy with signed blur radius
(`prefilter`), exposure from a histogram (`exposure`), pyramid and tile maxima (`mips`, `tiles`), ring
gather in two layers (`gather`), glow (`bloom_*`), and one full resolution pass (`composite`, `grade`,
`screen_fx`). The focus model is in `focus.wesl`, its input in `lens/focus.rs`.

Exposure has three parts. The meter (`exposure`) follows the picture like an eye, within a second or two, and
never closes by more than 3 stops per second. A reflex on top answers a glare of more than 0.8 stops within
three frames, takes up to 2 stops and is gone a third of a second later: a blast. It also bridges the way from
under the bed into the sun. Closing further for a blast would darken everything but its fire, which goes along
with only 30 % of the exposure (`STEADY` in the particles' `types.wesl`). A cut to another camera (`is_cut` in
`view.rs`) starts from the right value at once.

The third part is local (`areas`, `local_light`): as in a darkroom, big areas brighter than 1 are burnt in, so
a window has shapes and colours. Areas at 2, 4, 8 and 14 give up 0.5, 1.3, 2.1 and 2.7 stops; glints and what
is dark next to them stay. The picture is measured in 36 rows of square fields, each with a mean for its darker
and one for its brighter half, and every pixel asks the 16 fields around it for the area it belongs to.

Motion blur (`motion_blur`, off by default) comes first when it is switched on: tile maxima of the motion
vectors, then a gather that asks for every sample who lies in front (`motion.wesl`).

`volumetrics/node.rs`: `sun_rays` traces one depth map of the window as the sun sees it (512 x 512; from the
shadow maps without ray tracing), `march` walks the view ray through the prism behind the window and looks at
the lamps four times, dealt out by their exact contributions, with one shadow ray, at about 720 lines;
`filter` smooths over space and time; `add` spreads the result by distance. `motes.rs` draws 3,200 flakes
straight into a layer of the lens, each with its own circle of confusion, lit by the same sun map.

Never pass the `Lens` struct to a shader function by value: copying its array cost 8 ms at 4K.

**While driving everything is sharp**, and there is no film grain: people took both for faults of the picture. Each has a
switch (`lens_blur_driving`, `film_grain`). Menus, garage and the camera team keep the soft lens (`lens_blur`).

`prefilter` takes the nearest depth around every pixel, not the pixel's own. Colours are steadied by the upscaler, depths are
not, so the outline of something sharp in front counted as blurred background in every other frame and flickered.

## Try it

`lens_lab` (example of `render_rt`) renders a bedroom with blinds without a window; `--live 1` takes the
shaders from the source folder, so a shader change needs no build.

## Tuning

* If big bright areas look flat or grey, lower `PULL` in `local_light.wesl` (0.8); if windows still burn out,
  raise it, but keep it below 1. If shade around a window looks dirty, lower `DETAIL`.
* If bright red or orange looks like neon, raise `SPILL` in `grade.wesl` (0.10, it was 0.18 and made red
  paint under a strong lamp pink).
* If sunlit pictures look dull, raise `HIGHLIGHT` in `exposure.wesl` (1.9). If the picture pumps when somebody
  shoots, raise `DAZZLES` there.
* How milky the air gets when something explodes next to the camera is `HAZE` in `client_vfx/src/lights.rs`: the
  share of a flash that the dust in the air may show (`HazeShare`).
* Cost on an RTX 3090 Ti in a match: lens about 1 ms and volumetrics 0.5 ms at 3840 x 2160. The local exposure is part
  of it; if it is too much, raise `UNTOUCHED` in `local_light.wesl` to -1.
* The part of the window that its own frame shades still sends a beam: the sun map starts at the glass. A ray
  back towards the sun would cure it and break worse: the board that closes the sky outside would shade every
  beam.
* The reference mode shows no beams.
