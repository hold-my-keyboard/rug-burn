# rt-tiers: modes, presets, levels of detail, telemetry

Files: `crates/render_rt/src/{raster,hybrid,lod,settings.rs,telemetry}`. Newest decisions first inside each section.

## Raster and hybrid mode

Both draw Bevy's deferred G-buffer and light it with **one own pass** (`raster/room_lighting.wesl`) instead of
Bevy's: Bevy knows nothing of our surface classes (lacquer, glow-through, cloth) and would light every corner
of the room the same. Solari and the path tracer do not go through this code at all.

* **Room light** (`raster/bake/`): bounced light, worked out once on the processor, and only if the mode that runs reads it
  (`RtMode::uses_room_lighting`). `gather::watch` waits until the resource `RoomUnfinished` is gone and everything has been
  in place for a moment, copies the coarsest level of every mesh plus sun, lamps and `SkyPortal`s, and a background thread
  traces rays into a grid of ambient cubes (every 8 units) and up to 8 reflection pictures. Result goes to
  `asset_gen::cache` under a hash of everything it depends on; the second start loads it. `BakeState` tells how far
  it is. Every grid point also knows how far it sees along the axes and whether it is inside something, so light
  does not leak through shelves and the bed. New furniture (> 3 % of the surface area) bakes again.
* **What counts for the bake** is what carries `FixedRoom` itself (`ArenaEntity` requires it), children do not inherit it.
  Loose toys, pickups and cars differ from match to match: with them in it, no match ever found its light in the cache
  (473,240 to 474,150 triangles in six starts). A scene without a single `FixedRoom`, like the lab, counts all that rests.
  The order in which things were built does not matter for the hash.
* **Rays of the bake**: the strongest lamp at a point always gets its shadow ray, all the others together one more, picked by
  how much light they bring (`lamps_by_chance`). The reflection pictures ask every lamp, because noise would show there.
* **Threads of the bake**: half of the machine, two while the resource `KeepQuiet` is there. The client keeps it there during
  a match. That limit is for whoever switches from `Full` to another mode in the middle of one.
* **Windows are `SkyPortal`s**, the same as in the ray-traced modes: sun and sky come in through them only,
  what stands behind them is a picture and gives no light. A scene without portals gets sun from everywhere.
* **Raster**: sun through Bevy's cascades with an own penumbra search, own soft lamp shadows
  (`lamp_shadow.wesl`), shadow maps only for the `shadowed_lights` most important lamps (`shadows.rs` owns
  `shadow_maps_enabled` of every light), near light and occlusion from the screen (`near_light.wesl`),
  reflections from last frame's picture, then from the baked pictures. What is brighter than white in that picture (sparks,
  the shield) is averaged with its surroundings first, or it comes back as white dashes on the paint.
* **What shadow maps cost**: each is a picture of the room, for both processors. A point light needs six, so only two of them
  get maps (`MOST_ALL_AROUND`). The sun has its maps only while the beam from a window can be in the picture
  (`sunlight_in_view`: the window's rectangle pushed along the sunlight, against the sides of the picture, 1.5 s of delay).
  The Raster tier has three cascades, not two (the others ask for four): with two the second has 0.8 units per texel, and the
  stripes that the blinds throw are gone.
* **Hybrid** (`hybrid/trace.wesl`): from one of every four pixels one ray to the sun, one to one lamp (picked by
  how much light it brings), one short ray for light and shade near by, one reflection. No shadow maps.
* **Why reflections no longer shimmer**: people saw "shines that shift". The past was cut down to what the 25 rays around a
  pixel found (`limits` in `half.wesl`). When one ray in twenty hits the sunny spot, these 25 often all miss it, and the
  light came and went. Now the past may differ from them by as much as the mean of so few rays can be wrong. The sheen of
  rough things is averaged over up to 40 frames, fewer when the eye moves by the angle of their cone; rays bring home less
  light for them (`BRIGHTEST_SHEEN`), and from a roughness of 0.46 on (it was 0.55) the baked room has to do.
* **Turns** (`NO_RAY`): in a picture of 8 million pixels and more only every second block sends the near ray and the ray for a
  sheen. `found` in `half.wesl` fills the gaps from neighbours on the same surface. Mirrors and panes always get theirs.
  The random numbers of these rays are laid out along the chessboard (`noise_by_turns`): with the usual ones the blocks
  whose turn it is get numbers that belong together badly, and the shade under a car came out blotchy.
* **Fresh floor**: what a car has just uncovered has no past to average with, and that is the floor right behind the player's
  car, all the time. It was covered with faint clouds that boiled. The lamps had nothing to do with it, eight rays to them
  changed nothing; it was the shade under the car, from a single ray per block. `age` in `trace.wesl` now looks up for how
  long a block has been in the picture, and for 8 frames such a one sends up to five near rays at once (`CATCHING_UP`,
  `FIRST_LOOKS`), of which the first brings light and the others only shade. For 20 frames the blur also reaches farther
  there (`FRESH` in `half.wesl`). That costs 0.2 ms at 7680x2160, but only like this:
  * Only a block that comes out from behind something close to it gets more rays (`came_out` in `past.wesl`). At first
    everything did that was new in the picture. It looked cheap with `--fixed-step`, but in a real match the camera turns
    twice as far from one frame to the next, and comes out from under ramps: the rays took 11 ms instead of 5.6, and the game
    showed 29 pictures a second instead of 33. **Measure in real time as well, and look at `whole_run` in the report.**
  * `MAY_CATCH_UP` is the net below that. The card counts the blocks that send more, and if they are too many, each gets less.
  * The extra rays have a small loop of their own. When the whole search for light was in it, the pass took 1.3 ms longer,
    even where no block sent more than one ray.
* **Grain on the rug** (`past.wesl`): a block of four pixels finds itself again in the last frame by its distance and by the way
  it faces, and it used to face the way one of its pixels did, a different one in every frame. On the rug a pixel is a fibre
  that points anywhere, so half of the rug never found its past and stayed as grainy as on its first frame. Now a block faces
  the way all four do together (`block_normal`), and if none of the four blocks next to its old place fits, the ring around
  them is searched. Sun and lamps get their rays by this direction, too. Reading the four pixels all at once is 1 ms faster at
  7680x2160 than one after the other.
* **Wisps of fog on dark plastic** (`WIDER` in `half.wesl`): the button below a pickup and the wood beside it looked as if thin
  smoke hung over them, and the pickup in the green glow was patchy. That was no fog but noise: at 7680x2160 the blur reached
  only 12 of the full pixels, and what few rays find has blotches that are larger. The second blur now goes up to three times as
  far for two kinds of light that have no detail to lose: a sheen (as far as the cone it comes from allows,
  `reach_of_sheen`) and what something glowing throws on things near by (`reach_of_glow`). Of near light only the
  colour is spread, the shade where two things touch stays sharp. Costs 0.4 ms at 7680x2160.
* **Lamps by tiles** (`collect_lamps`): there are hundreds of lamps in the room, most of which light a few centimetres. Every
  pixel asked all of them which one to send its ray to, and that took 5.6 of the 9.3 ms of the pass, more than all rays
  together. Now each tile of 8 x 8 half pixels first notes which lamps reach into it at all: the same choice for 2.3 ms. Where
  all lamps together bring less than anybody could see (`UNSEEN`), there is no ray.
* **Glass** is class 4. `shading.wesl` splits it into what dust scatters and what goes through (`Shaded.passes`). Hybrid
  sends one more ray through, scattered by the roughness of the pane as in `room_solari` (`look_through_pane`), and puts both
  pictures of the pane, already weighted, into the reflection signal. Raster shows a tenth of its colour instead
  (`DARK_PANE`, the value `room_solari` uses for panes in reflections).
* **`trace.wesl` has its own `first_hit`** instead of Solari's `trace_ray`, so a change of that one's parameters does
  not break the hybrid mode unnoticed (shaders are only compiled when the mode runs).
* **`shadows.rs` runs in `PostUpdate` before Bevy's light systems.** Later is too late: Bevy panics on a sun that has
  shadows but no cascades in that frame, which was a crash when somebody switched from rays to `Off` in the menu.
* **`raster/half.rs`** takes the noise out of both (time, two blur steps). It is not the `denoise` stage of the Full mode,
  which takes one light texture that already has everything in it. There is no picture of the full size in between: the
  lighting pass itself fetches light for a pixel from those of the four blocks around it that lie on its surface (`raise` in
  `room_lighting.wesl`).

## Telemetry

* `gpu_ms`: from the first to the last command of a frame, by two timestamps of our own around everything Bevy
  records. The sum of the passes is a little less (barriers, copies).
* `passes`: Bevy's spans, only the outermost ones, only passes that ran in the last half second.
* `draw_calls`, `triangles`, `instances`: read back from the indirect draw commands every 8th frame, after culling
  on the graphics card; `tested_instances` is how many were candidates (all views together).
* `memory`: blocks the driver really reserved for us, by kind.
* `cpu_ms`: busy time of the slower of game and render thread, without waiting for the screen.

## Occlusion culling

`GameCamera` requires `OcclusionCulling` (Bevy's two passes work with the deferred prepass in 0.20.1). Bevy builds its depth
pyramid from the whole depth texture, but at a render scale below 1 we draw only its corner; `culling.rs` copies the
corner to full size first and lets Bevy's own pipelines do the rest.

**No gain is proven.** In the lab the frustum test leaves 20 to 37 of 212 to 380 instances, and occlusion culling took none
to two more away, no more than the scene itself differs from run to run. The pictures differ by noise only (36 to 62 dB).
The runs with and without it were on different cards, so their frame times say nothing. Its own two passes
(`mip_generation::early_downsample_depth`, `late_mesh_preprocessing`) cost 0.05 ms at 1080p on the 3090 Ti, in single runs
up to 0.7 ms. Below a render scale of 1 there is the copy in `culling.rs` on top, which nobody has timed.
To settle it, compare `instances` and `gpu_ms` of `tools/game bench` in the furnished room, on one card, with and without
`OcclusionCulling` on the camera. With it, the last frames of the measured matches drew 327 of 371 tested meshes in hybrid
and 255 of 275 in full ray tracing at 1080p, 537 of 916 at 1440p and 1707 of 3035 at 4K. Every run ended in another place of
the room, and frustum and occlusion are not told apart in these numbers, so this proves nothing yet either.

## Levels of detail

* `asset_gen::simplify::levels(&MeshData, count) -> Vec<MeshData>`: level 0 is the input, level `i`
  keeps `keep(i)` of the triangles (100 / 40 / 15 / 5 %) but never moves a surface further than
  `max_error(i)` (0 / 0.4 / 1.2 / 3 % of the longest side). meshoptimizer, no position update, so every
  kept vertex is an original vertex: the bounding box and the corners are exact at every level, nothing
  folds over. Normals and UVs take part in the error (seams and hard edges stay: vertices that share a
  position but not an index are never merged). Level 2 may drop tiny disconnected parts, level 3 may cross
  UV seams. Open borders stay where they are up to level 2, because a thing of several surfaces is several meshes that
  meet there. Results are cached on disk (`asset_gen::cache`) under a hash of the mesh.
* `asset_gen::simplify::complete_model(&mut ModelData, count)` fills the levels a Blender model lacks.
* `render_rt::lod`: `lod_meshes(&mut Assets<Mesh>, &MeshData, kind, count)` builds the handles for
  `visual_lods`; the `select` system picks the level for every `Lods` entity so that the surface error
  on screen stays under 1 px / `lod_bias`, with 20 % hysteresis, and swaps `Mesh3d` and
  `RaytracingMesh3d` in the same system run. `LodStats` counts entities per level.
* Solari builds a BLAS for every raytracing-compatible mesh asset as soon as it exists, so all levels
  are resident. Swapping costs nothing, but VRAM holds ~1.6x the LOD0 triangles.
